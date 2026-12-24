use super::Frame;
use win_desktop::Layer;
use windows::{
    core::{Error, Interface, Result},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D11::*,
            DirectComposition::DCompositionCreateSurfaceHandle,
            Dxgi::{Common::*, *},
        },
    },
};

fn context(op: &'static str) -> impl FnOnce(Error) -> Error {
    move |e| Error::new(e.code(), format!("{op} failed, {e}"))
}

pub(super) struct SurfaceHandle(HANDLE);
impl Drop for SurfaceHandle {
    fn drop(&mut self) {
        if let Err(e) = unsafe { CloseHandle(self.0) } {
            eprintln!("CloseHandle failed, {e}");
        }
    }
}

pub(super) enum Output {
    Direct {
        swap: IDXGIDecodeSwapChain,
        texture: ID3D11Texture2D,
        _handle: SurfaceHandle,
    },
    Flip {
        swap: IDXGISwapChain1,
        _handle: SurfaceHandle,
        context: ID3D11DeviceContext,
        crop: D3D11_BOX,
    },
}

unsafe fn factory(device: &ID3D11Device) -> Result<IDXGIFactory2> {
    device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()
}

impl Output {
    pub(super) unsafe fn create(
        layer: &Layer,
        device: &ID3D11Device,
        frame: &Frame,
        size: (u32, u32),
        prefer_decode: bool,
    ) -> Result<Self> {
        if prefer_decode
            && frame.desc.ArraySize > 1
            && frame.desc.BindFlags & D3D11_BIND_DECODER.0 as u32 != 0
        {
            match Self::direct(layer, device, frame, size) {
                Ok(v) => {
                    eprintln!("Using direct NV12 decoder array");
                    return Ok(v);
                }
                Err(e) => eprintln!("DXGI decode swap chain unavailable, {e}"),
            }
        }
        Self::flip(layer, device, size)
    }

    unsafe fn direct(
        layer: &Layer,
        device: &ID3D11Device,
        frame: &Frame,
        (w, h): (u32, u32),
    ) -> Result<Self> {
        // COMPOSITIONOBJECT_READ | COMPOSITIONOBJECT_WRITE from dcomptypes.h.
        let handle = SurfaceHandle(DCompositionCreateSurfaceHandle(3, None)?);
        let media: IDXGIFactoryMedia = factory(device)?.cast()?;
        let resource: IDXGIResource = frame.texture.cast()?;
        let swap = media
            .CreateDecodeSwapChainForCompositionSurfaceHandle(
                device,
                Some(handle.0),
                &DXGI_DECODE_SWAP_CHAIN_DESC {
                    Flags: DXGI_SWAP_CHAIN_FLAG_FULLSCREEN_VIDEO.0 as u32,
                },
                &resource,
                None,
            )
            .map_err(context("CreateDecodeSwapChainForCompositionSurfaceHandle"))?;
        let rect = RECT {
            left: 0,
            top: 0,
            right: w as i32,
            bottom: h as i32,
        };
        swap.SetSourceRect(&rect)
            .map_err(context("SetSourceRect"))?;
        swap.SetDestSize(w, h).map_err(context("SetDestSize"))?;
        swap.SetTargetRect(&rect)
            .map_err(context("SetTargetRect"))?;
        swap.SetColorSpace(
            DXGI_MULTIPLANE_OVERLAY_YCbCr_FLAG_BT709
                | DXGI_MULTIPLANE_OVERLAY_YCbCr_FLAG_NOMINAL_RANGE,
        )?;
        let content = layer
            .device()
            .CreateSurfaceFromHandle(handle.0)
            .map_err(context("CreateSurfaceFromHandle"))?;
        layer.visual().SetContent(&content)?;
        layer.commit(w, h)?;
        Ok(Self::Direct {
            swap,
            texture: frame.texture.clone(),
            _handle: handle,
        })
    }

    pub(super) unsafe fn flip(
        layer: &Layer,
        device: &ID3D11Device,
        (w, h): (u32, u32),
    ) -> Result<Self> {
        let factory: IDXGIFactoryMedia = factory(device)?.cast()?;
        let handle = SurfaceHandle(DCompositionCreateSurfaceHandle(3, None)?);
        let mut desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: (DXGI_SWAP_CHAIN_FLAG_YUV_VIDEO.0 | DXGI_SWAP_CHAIN_FLAG_FULLSCREEN_VIDEO.0)
                as u32,
            ..Default::default()
        };
        let swap = match factory.CreateSwapChainForCompositionSurfaceHandle(
            device,
            Some(handle.0),
            &desc,
            None,
        ) {
            Ok(s) => {
                eprintln!("NV12 FLIP_DISCARD accepted");
                s
            }
            Err(e) => {
                eprintln!("NV12 FLIP_DISCARD rejected, {e}. Retrying FLIP_SEQUENTIAL.");
                desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
                factory
                    .CreateSwapChainForCompositionSurfaceHandle(device, Some(handle.0), &desc, None)
                    .map_err(|err| {
                        Error::new(
                            err.code(),
                            format!("NV12 composition is unavailable, {err}"),
                        )
                    })?
            }
        };
        swap.cast::<IDXGISwapChain3>()?
            .SetColorSpace1(DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709)?;
        let content = layer
            .device()
            .CreateSurfaceFromHandle(handle.0)
            .map_err(context("CreateSurfaceFromHandle"))?;
        layer.visual().SetContent(&content)?;
        layer.commit(w, h)?;
        eprintln!("Using two-buffer NV12 flip presentation (one GPU copy per frame)");
        Ok(Self::Flip {
            swap,
            _handle: handle,
            context: device.GetImmediateContext()?,
            crop: D3D11_BOX {
                left: 0,
                top: 0,
                front: 0,
                right: w,
                bottom: h,
                back: 1,
            },
        })
    }

    /// False requests demotion from a decoder swap chain to an ordinary chain.
    pub(super) unsafe fn present(&self, frame: &Frame) -> Result<bool> {
        match self {
            Self::Direct { swap, texture, .. } => {
                if *texture != frame.texture {
                    return Ok(false);
                }
                if let Err(e) = swap.PresentBuffer(frame.slice, 1, DXGI_PRESENT(0)).ok() {
                    frame.texture.GetDevice()?.GetDeviceRemovedReason()?;
                    eprintln!("PresentBuffer failed, {e}");
                    return Ok(false);
                }
            }
            Self::Flip {
                swap,
                context,
                crop,
                ..
            } => {
                // D3D11 rotates buffer zero automatically. Copy just the visible
                // NV12 region, excluding any macroblock padding on the decoder.
                let back: ID3D11Texture2D = swap.GetBuffer(0)?;
                context.CopySubresourceRegion(
                    &back,
                    0,
                    0,
                    0,
                    0,
                    &frame.texture,
                    frame.slice,
                    Some(crop),
                );
                swap.Present(1, DXGI_PRESENT(0)).ok()?;
            }
        }
        Ok(true)
    }
}
