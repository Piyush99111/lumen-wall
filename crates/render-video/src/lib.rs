//! GPU-resident, silent, looping video. The caller initializes COM.
mod present;
use present::Output;
use std::{
    path::Path,
    time::{Duration, Instant},
};
use win_desktop::Layer;
use windows::{
    core::{Error, Interface, Result, GUID, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::Common::DXGI_FORMAT_NV12,
        },
        Media::MediaFoundation::*,
        System::Com::StructuredStorage::PROPVARIANT,
    },
};

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
struct Media;
impl Drop for Media {
    fn drop(&mut self) {
        if let Err(e) = unsafe { MFShutdown() } {
            eprintln!("MFShutdown failed, {e}");
        }
    }
}

struct Frame {
    // Holding the sample prevents MF recycling this slice before presentation.
    _sample: IMFSample,
    texture: ID3D11Texture2D,
    desc: D3D11_TEXTURE2D_DESC,
    slice: u32,
    pts: i64,
    duration: Duration,
}

impl Frame {
    unsafe fn new(
        sample: IMFSample,
        device: &ID3D11Device,
        pts: i64,
        size: (u32, u32),
    ) -> Result<Self> {
        let buffer: IMFDXGIBuffer = sample
            .GetBufferByIndex(0)?
            .cast()
            .map_err(|_| Error::new(E_FAIL, "Decoder did not supply a GPU surface"))?;
        let mut ptr = std::ptr::null_mut();
        buffer.GetResource(&ID3D11Texture2D::IID, &mut ptr)?;
        if ptr.is_null() {
            return Err(E_POINTER.into());
        }
        // GetResource returned an owned reference for this exact IID.
        let texture = ID3D11Texture2D::from_raw(ptr);
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut desc);
        let slice = buffer.GetSubresourceIndex()?;
        if desc.Format != DXGI_FORMAT_NV12
            || desc.Width < size.0
            || desc.Height < size.1
            || desc.MipLevels != 1
            || slice >= desc.ArraySize
            || desc.SampleDesc.Count != 1
            || texture.GetDevice()? != *device
        {
            return Err(Error::new(E_FAIL, "Incompatible D3D11 NV12 decoder output"));
        }
        let duration = ticks(sample.GetSampleDuration().unwrap_or(333_333))
            .clamp(Duration::from_millis(1), Duration::from_secs(1));
        Ok(Self {
            _sample: sample,
            texture,
            desc,
            slice,
            pts,
            duration,
        })
    }
}

fn ticks(t: i64) -> Duration {
    Duration::from_nanos((t.max(0) as u64).saturating_mul(100))
}

unsafe fn open_reader(path: &Path, manager: &IMFDXGIDeviceManager) -> Result<IMFSourceReader> {
    let mut attrs = None;
    MFCreateAttributes(&mut attrs, 6)?;
    let attrs = attrs.ok_or(E_POINTER)?;
    attrs.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, manager)?;
    attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
    attrs.SetUINT32(&MF_SOURCE_READER_DISABLE_DXVA, 0)?;
    attrs.SetUINT32(&MF_READWRITE_D3D_OPTIONAL, 0)?;
    attrs.SetUINT32(&MF_LOW_LATENCY, 1)?;
    // Default encoder binding on some drivers makes the decoder array ineligible
    // for IDXGIDecodeSwapChain. Request only the decoder binding.
    attrs.SetUINT32(
        &MF_SOURCE_READER_D3D11_BIND_FLAGS,
        D3D11_BIND_DECODER.0 as u32,
    )?;

    let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attrs)?;
    reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
    reader.SetStreamSelection(VIDEO, true)?;

    let codec = reader
        .GetNativeMediaType(VIDEO, 0)?
        .GetGUID(&MF_MT_SUBTYPE)?;
    if ![MFVideoFormat_H264, MFVideoFormat_HEVC, MFVideoFormat_AV1].contains(&codec) {
        return Err(Error::new(
            E_INVALIDARG,
            "Expected an H.264, HEVC or AV1 video stream",
        ));
    }
    let ty = MFCreateMediaType()?;
    ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    ty.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;

    reader.SetCurrentMediaType(VIDEO, None, &ty)?;
    Ok(reader)
}

unsafe fn dimensions(reader: &IMFSourceReader) -> Result<(u32, u32)> {
    let ty = reader.GetCurrentMediaType(VIDEO)?;
    let packed = ty.GetUINT64(&MF_MT_FRAME_SIZE)?;
    let (w, h) = ((packed >> 32) as u32, packed as u32);
    if ty.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_NV12 || w == 0 || h == 0 || (w | h) & 1 != 0 {
        return Err(Error::new(
            E_INVALIDARG,
            "Expected even dimensions and 8-bit NV12",
        ));
    }
    Ok((w, h))
}

/// The current sample stays pinned until the following sample is presented.
/// Only these two slots are owned by the application. MF manages its own DPB.
pub struct Player {
    layer: Layer,
    output: Option<Output>,
    ring: [Option<Frame>; 2],
    reader: IMFSourceReader,
    _manager: IMFDXGIDeviceManager,
    device: ID3D11Device,
    _media: Media,
    size: (u32, u32),
    pending: usize,
    next: Instant,
    last_due: Option<Instant>,
    prefer_decode: bool,
    empty_reads: u32,
    interval: i64,
    next_pts: Option<i64>,
}

impl Player {
    pub fn new(layer: Layer, path: &Path, prefer_decode: bool) -> Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let media = Media;
            let mut device = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device = device.ok_or(E_POINTER)?;
            let threading: ID3D11Multithread = device.GetImmediateContext()?.cast()?;
            let _previous = threading.SetMultithreadProtected(true);
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or(E_POINTER)?;
            manager.ResetDevice(&device, token)?;
            let reader = open_reader(path, &manager)?;
            let size = dimensions(&reader)?;

            Ok(Self {
                layer,
                output: None,
                ring: [None, None],
                reader,
                _manager: manager,
                device,
                _media: media,
                size,
                pending: 0,
                next: Instant::now(),
                last_due: None,
                prefer_decode,
                empty_reads: 0,
                interval: std::env::var("LUMEN_VIDEO_FPS")
                    .ok()
                    .and_then(|s| s.parse::<i64>().ok())
                    .filter(|fps| (1..=120).contains(fps))
                    .map_or(0, |fps| 10_000_000 / fps),
                next_pts: None,
            })
        }
    }
    pub fn alive(&self) -> bool {
        self.layer.alive()
    }
    pub fn deadline(&self) -> Instant {
        self.next
    }

    unsafe fn read(&mut self) -> Result<()> {
        let (mut flags, mut pts, mut sample) = (0, 0, None);
        self.reader.ReadSample(
            VIDEO,
            0,
            None,
            Some(&mut flags),
            Some(&mut pts),
            Some(&mut sample),
        )?;
        if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
            return Err(E_FAIL.into());
        }
        if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            self.size = dimensions(&self.reader)?;
            self.output = None;
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            self.next_pts = None;
            self.reader
                .SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(0i64))?;
        }
        let Some(sample) = sample else {
            self.empty_reads += 1;
            if self.empty_reads > 100 {
                return Err(Error::new(E_FAIL, "No decodable video frames"));
            }
            self.next = Instant::now() + Duration::from_millis(2);
            return Ok(());
        };
        self.empty_reads = 0;
        // Skip presentations using source timestamps. Keep the playback clock at normal speed.
        if self.interval > 0 {
            let due = self.next_pts.unwrap_or(pts);
            if pts.saturating_add(1000) < due {
                self.next = Instant::now();
                return Ok(());
            }
            self.next_pts = Some(due.saturating_add(self.interval).max(pts.saturating_add(1)));
        }
        let frame = Frame::new(sample, &self.device, pts, self.size)?;
        let now = Instant::now();
        self.next = match (&self.ring[self.pending ^ 1], self.last_due) {
            (Some(previous), Some(due)) => {
                let delta = ticks(pts.saturating_sub(previous.pts));
                let wait = if delta.is_zero() || delta > Duration::from_secs(10) {
                    previous.duration
                } else {
                    delta
                };
                (due + wait).max(now)
            }
            _ => now,
        };
        self.ring[self.pending] = Some(frame);
        Ok(())
    }

    /// At most one synchronous read or one presentation per call. Return to
    /// the message pump after decoding, even if the frame is already due.
    pub fn draw(&mut self) -> Result<()> {
        if Instant::now() < self.next {
            return Ok(());
        }
        unsafe {
            let Some(frame) = self.ring[self.pending].as_ref() else {
                return self.read();
            };
            if self.output.is_none() {
                self.output = Some(Output::create(
                    &self.layer,
                    &self.device,
                    frame,
                    self.size,
                    self.prefer_decode,
                )?);
            }
            let output = self.output.as_ref().ok_or(E_UNEXPECTED)?;
            if !output.present(frame)? {
                // Some MFTs rotate separate texture allocations, or the overlay
                // cannot scan out this array. Switch once, never once per frame.
                self.prefer_decode = false;
                let flip = Output::flip(&self.layer, &self.device, self.size)?;
                flip.present(frame)?;
                self.output = Some(flip);
            }
            self.last_due = Some(self.next);
            self.pending ^= 1;
            self.ring[self.pending] = None;
            self.next = Instant::now();
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_clock_units() {
        assert_eq!(ticks(10_000_000), Duration::from_secs(1));
        assert_eq!(ticks(-4), Duration::ZERO);
    }
}
