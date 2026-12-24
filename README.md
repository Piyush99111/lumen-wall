# lumen-wall

Windows 11 wallpaper daemon with a DX12 shader renderer and a D3D11 video renderer.
The default animates the primary display with [Drift](crates/render-wgpu/src/drift.wgsl).
Right-click the teal tray icon to pause, resume or quit.

## Build and run

Use an x64 Windows 11 desktop, a recent stable Rust MSVC toolchain, the MSVC C++ build tools and a Windows SDK. Run these commands from the directory containing [Cargo.toml](Cargo.toml).

```powershell
cargo build --release --locked
.\target\release\lumen-wall.exe
```

Run one instance at a time. Quit through the tray before trying a different command.

```powershell
.\target\release\lumen-wall.exe --all --scale 0.6 --fps 20
.\target\release\lumen-wall.exe --shader .\crates\render-wgpu\src\drift.wgsl
.\target\release\lumen-wall.exe --video "D:\Wallpapers\coast.mp4"
.\target\release\lumen-wall.exe --video "D:\Wallpapers\coast.mp4" --flip
```

Run in a terminal to see diagnostics. No service, elevation, login registration or persistent wallpaper changes are required. The engine stretches content to each monitor. Match the source aspect ratio to the display.

## Rendering

- [win-desktop](crates/win-desktop/src/lib.rs) discovers Explorer's wallpaper layer using the undocumented 0x052C message. On raised desktops it places the child directly below the icon view and above the child WorkerW. On classic desktops it uses the top-level WorkerW behind the icon host. If neither relationship is present it returns an error. Windows updates or an Explorer restart can change this arrangement.
- [render-wgpu](crates/render-wgpu/src/lib.rs) uses DX12 with low-power adapter preference, FIFO presentation and one frame of requested maximum latency. The default 0.75 scale shades 56.25% of native pixels at 24 fps. Valid scales are greater than zero through one. FPS ranges from 1 through 240. Supply a complete WGSL module with `vs_main` and `fs_main`. The vertex stage receives indices 0, 1 and 2, with no vertex buffers. Group 0 binding 0 is a 16-byte uniform `vec4f(seconds, scaled_width, scaled_height, 0)`. See the bundled shader.
- [render-video](crates/render-video/src/lib.rs) loops a silent local video at source timestamps. Use an even-sized, 8-bit SDR BT.709 limited-range H.264, HEVC or AV1 stream. Windows needs the matching Media Foundation codec and a compatible GPU driver. DXVA is requested through the [D3D manager](https://learn.microsoft.com/en-us/windows/win32/medfound/mf-source-reader-d3d-manager). CPU-only samples are rejected. Check the GPU Video Decode engine to verify hardware acceleration on a given driver.
- [daemon](crates/daemon/src/main.rs) runs a Win32 message pump. It checks monitor work areas every 250 ms and checks the power saver flag before rendering. Pausing destroys the affected renderer, detaches the visual and releases its COM objects. This restores the original background. Resuming creates a fresh renderer and restarts media from the beginning.

### Video presentation paths

The default first tries an [IDXGIDecodeSwapChain](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_3/nf-dxgi1_3-idxgifactorymedia-createdecodeswapchainforcompositionsurfacehandle) for compatible decoder texture arrays. It presents the decoded slice directly through a composition surface handle. This avoids an application-level GPU copy. Driver and DWM behavior can still involve other transfers.

A normal flip chain owns its back buffers. It cannot adopt arbitrary Source Reader samples. If direct presentation is unavailable or you specify `--flip`, the renderer tries a two-buffer NV12 FLIP_DISCARD chain. It retries with FLIP_SEQUENTIAL, using the same [media factory and composition surface handle](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_3/nf-dxgi1_3-idxgifactorymedia-createswapchainforcompositionsurfacehandle). This path performs one NV12 GPU-to-GPU copy per frame without CPU readback or an application RGB intermediate. See [present.rs](crates/render-video/src/present.rs).

## Verification

```powershell
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
.\target\release\lumen-wall.exe --probe
.\target\release\lumen-wall.exe --probe --video "D:\Wallpapers\coast.mp4"
.\target\release\lumen-wall.exe --probe --video "D:\Wallpapers\coast.mp4" --flip
```

The probe creates a hidden 1920 × 1080 window for eight seconds, without contacting Explorer or starting the tray. It exercises resource creation and submission. Check visible output separately.

1. Run normally and verify that desktop icons remain clickable. With `--all`, maximize an opaque window on one display. That display should stop while the other continues. Exactly 5% uncovered still counts as visible.
2. Minimize the window to resume. Try Pause and Resume, then enable Windows energy saver. GPU work from the renderer should stop once detected. A synchronous decoder read or driver call already in progress can delay the next scan.
3. Quit through the tray. Check that the original desktop is visible and the process exits.

Occlusion uses disjoint rectangles after subtracting visible, non-minimized, uncloaked application windows. It skips shell backgrounds, taskbars and transparent-style windows. Partial opacity, nonrectangular windows and rounded corners are approximated.

## Memory and bandwidth

The 50 MB target depends on the codec, GPU driver, number of displays and the memory counter. The two-slot sample ring limits application-held samples. The decoder reference pool, DWM buffers and driver allocations are additional. Each visible display under `--all` has its own renderer. Prefer a single output and a video encoded at or below display resolution on integrated graphics.

One second after rendering begins the daemon asks Windows to [trim its working set](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-emptyworkingset) once. This evicts eligible resident pages, including code used during startup. Active pages fault back in and a brief stutter is possible. Committed allocations remain. Use `--no-trim` for comparison. The probe reports total and private resident memory at the end, peak working set, and private commit, in decimal MB. Startup peaks can exceed 50 MB.

Measure steady-state memory with the desktop visible and again while paused. In Task Manager compare private working set, total working set, shared GPU memory and GPU engine activity separately. In PowerShell, total resident MB can be sampled with the following command.

```powershell
Get-Process -Name lumen-wall | Select-Object Id, @{Name='ResidentMB'; Expression={[math]::Round($_.WorkingSet64 / 1e6, 1)}}
```

### Local release checks

Nine tests passed, including a hidden Win32 parent with both classic and raised child arrangements. The MSVC build embeds [windows.manifest](windows.manifest) for [layered child window compatibility](https://learn.microsoft.com/en-us/windows/win32/winmsg/using-windows). The following eight-second runs used the hidden 1080p probe on Intel Arc graphics with the default one-time trim. All figures are decimal MB. The source videos were short synthetic local clips.

| Input | Presentation | Final working set | Peak working set | Private commit |
| --- | --- | ---: | ---: | ---: |
| Drift at 0.75 scale | DX12 | 14.5 | 167.1 | 174.9 |
| H.264 720p | Direct NV12 array | 14.4 | 97.4 | 74.9 |
| H.264 720p with --flip | NV12 flip discard | 14.6 | 102.1 | 75.2 |
| HEVC 360p | NV12 flip discard | 16.8 | 99.6 | 80.0 |
| AV1 360p | NV12 flip discard | 14.8 | 106.2 | 80.3 |

These measurements cover a single hidden renderer. They do not establish a 50 MB ceiling. Explorer integration, visible output, tray actions, physical power transitions, multi-monitor behavior and GPU bandwidth were not measured on the live desktop. The AV1 test used a conventional MP4 container. An image-sequence container with modified branding stalled during Media Foundation source opening. Use ordinary seekable video files. Source opening and decoding are synchronous and a stalled codec can delay the tray and pause checks. Some decoders report padded frame dimensions. The renderer uses the negotiated NV12 frame size and does not apply custom display apertures or rotation metadata.
