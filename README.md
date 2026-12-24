# Lumen Wall

A Windows 11 live wallpaper app with a preview gallery, local video playback, seven procedural wallpapers and four customizable widgets. Browse a wallpaper without changing your desktop, choose how much work the GPU should do, then select **Apply wallpaper**.

![Example Lumen Wall widgets in Dusk, Paper and Floating styles](docs/widgets.png)

*The preview uses sample data. Each widget has its own style and settings.*

## Get started

### If you already have the portable folder

1. Extract the folder somewhere writable. Keep `DriftPanel.exe`, `lumen-wall.exe` and `Wallpapers` together.
2. Double-click **DriftPanel.exe**. Select a wallpaper on the left to see it move in the preview.
3. Choose **Balanced** for a first run and select **Apply wallpaper**. Minimize the panel to see your desktop. The wallpaper can pause automatically when a window covers the screen.
4. Choose a widget along the bottom, adjust its preview and click **Save**.

Minimizing the panel keeps the applied wallpaper and widgets running. Closing it stops its wallpaper and closes the widgets. Widget choices persist between launches. Apply a wallpaper again after restarting. No account, plugin or web service is needed at runtime.

### Build from this repository

The repository contains source and the seven WGSL wallpapers. **All videos, compiled programs and personal widget settings stay local.** A GitHub source ZIP needs to be built once.

Use Windows 11 x64, the [Rust MSVC toolchain](https://rustup.rs/), Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK, and the Windows .NET Framework 4.x components. The panel uses the Framework C# compiler. The first Rust build downloads locked Cargo dependencies. Use a hardware DX12 adapter for shaders and D3D11 video support for video playback.

Download the source ZIP and open PowerShell in the extracted folder containing `Cargo.toml`, or clone with an account that can access the repository.

```powershell
git clone https://github.com/Piyush99111/lumen-wall.git
cd lumen-wall
```

Run this from the project root.

```powershell
.\Build.ps1 -Run
```

[Build.ps1](Build.ps1) compiles both executables, copies the shader collection to `dist\Wallpapers` and launches the gallery. Omit `-Run` to build only. For future launches open `dist\DriftPanel.exe` directly. Close a running copy from `dist` before rebuilding. The script refreshes the supplied shaders, so give edited copies different names.

<details>
<summary>Manual build in PowerShell</summary>

```powershell
cargo build --release --locked --target-dir target
New-Item -ItemType Directory -Force dist\Wallpapers | Out-Null
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /optimize+ /target:winexe /out:dist\DriftPanel.exe DriftPanel.cs DeskTile.cs TileEditor.cs WidgetArt.cs
Copy-Item target\release\lumen-wall.exe, Gallery.txt dist
Copy-Item Wallpapers\*.wgsl dist\Wallpapers
.\dist\DriftPanel.exe
```

</details>

## Gallery and playback

- Choose from **Aurora Lake**, **Code Rain**, **Drift**, **Midnight Peaks**, **Singularity**, **Solar Tide** and **Sonar**.
- **Open folder** opens your local library. Add MP4 videos or WGSL shaders and choose **Refresh**. The gallery also reads files beside the executables. Keep filenames unique across both locations.
- **Pause preview** releases the preview renderer. Applying also stops the preview. Browsing after applying can run two renderers until you minimize or pause the preview.
- **Stop wallpaper** ends desktop playback while leaving the widgets available. Right-click the teal engine tray icon for **Pause**, **Resume** or **Quit**.
- The panel targets the primary display. The command-line engine also supports independent playback across all screens. Content stretches to the display, so match the source aspect ratio to your monitor.

### Efficiency presets

| Preset | Shader resolution and rate | Local MP4 with matching copy | MP4 without a copy |
| --- | --- | --- | --- |
| Eco | 50% per axis at 15 fps | Eco file, intended for 540p15 | Source decode, 15 fps presentation cap |
| Balanced | 75% per axis at 24 fps | Balanced file, intended for 720p24 | Source decode, 24 fps presentation cap |
| Full resolution / Original | 100% at 30 fps | Original | Original |

A presentation cap skips display submissions while preserving the playback timeline. A smaller encoded copy also reduces decoding work. The gallery does not transcode on import. It uses a copy when the filename matches and the copy is at least as new as the original. Changing the preset affects the preview. Choose **Apply wallpaper** to update the desktop.

```text
dist/
  DriftPanel.exe
  lumen-wall.exe
  Wallpapers/
    Drift.wgsl
    Rain.mp4
    Eco/Rain.mp4
    Balanced/Rain.mp4
```

Use local, seekable 8-bit SDR video. Playback is silent. The engine selects only the video stream. H.264, HEVC and AV1 support depends on installed Media Foundation codecs and GPU drivers. For best compatibility start with a standard H.264 MP4 with even dimensions.

## Widget controls

Choose any combination. The four widgets are separate, draggable windows. They work without a wallpaper. They are independent of Explorer's icon layer and may be covered by other apps unless you select **Always on top**.

| Widget | What it shows | How to use it |
| --- | --- | --- |
| Clock + date | Local time, date, a moving sun or moon over mountains | Pick 12 or 24 hours, seconds and a personal line. Leave it blank for the UTC offset. |
| System monitor | CPU load, RAM use, battery level and a CPU graph | Readings refresh every two seconds. The graph fills over a minute. A dash indicates unavailable data. |
| Focus timer | Task, countdown, percentage and progress ring | Pick 1–180 minutes. Use Start, Pause, Resume or Reset. Changing the duration resets the session. Closing the app ends it. |
| Calendar | Current month with today highlighted | Browse with the arrows. Click the month heading to return to today. Choose Sunday or Monday as the first day. |

In the editor, choose **Dusk**, **Paper** or **Floating**. Floating leaves the wallpaper visible behind the text. Choose a swatch or a custom accent, size from 65–180%, and opacity from 30–100%. The editor scales the preview to fit.

- **Save** applies the draft. **Cancel** leaves the desktop unchanged.
- Drag to move a widget. Right-click to customize, lock its position or hide it. A lock prevents dragging and keeps the controls usable.
- To recover a misplaced widget, open its editor from the gallery, choose **Reset position** and save.
- Settings, including any message or task name, are stored in plain text in `widget-0.txt` through `widget-3.txt` beside the panel. Keep them private. Older ten-line settings files load automatically.

## Engine commands

Run from the project root after building. For standalone use, stop the gallery's applied wallpaper first. Quit each engine through the tray before trying another.

```powershell
.\dist\lumen-wall.exe
.\dist\lumen-wall.exe --all --scale 0.6 --fps 20
.\dist\lumen-wall.exe --shader ".\Wallpapers\Midnight Peaks.wgsl"
.\dist\lumen-wall.exe --video "D:\Wallpapers\coast.mp4"
.\dist\lumen-wall.exe --video "D:\Wallpapers\coast.mp4" --flip
.\dist\lumen-wall.exe --help
```

The built-in shader is Drift. Shader scale is greater than zero through one, with a rate of 1–240 fps. Video uses source timestamps. `--flip` selects the GPU-copy presentation path. `--no-trim` disables the one-time startup working set trim.

## Troubleshooting and tests

| Symptom | Check |
| --- | --- |
| Preview works but the desktop looks unchanged | Click Apply, expose the primary desktop and check Windows energy saver. Playback pauses below 5% uncovered work area and restarts when visible. |
| Video is missing | Use the folder opened by the running app. Keep the original outside the preset subfolders and choose Refresh. |
| Media fails to load | Try a local H.264 file, check Windows codec support and try the standalone video command with `--flip`. |
| Widget is missing | Enable Show widget, reset its position and save. Check that the gallery is running and the folder is writable. |
| Explorer has restarted or changed layout | Stop and reapply the wallpaper. The behind-icons host relies on undocumented shell behavior. |

```powershell
.\Build.ps1 -Test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
.\dist\lumen-wall.exe --probe
.\dist\lumen-wall.exe --probe --video "D:\Wallpapers\coast.mp4"
```

The test build runs the Rust suite and [widget checks](tests/WidgetTests.cs). The latter briefly open test windows on a Windows desktop. The eight-second engine probe uses a hidden 1080p target without attaching to Explorer. To check visible behavior, apply a wallpaper, verify that icons remain clickable, cover and uncover the desktop, and check tray pause and resume.

## Implementation

[DriftPanel.cs](DriftPanel.cs) hosts a preview child window and controls the desktop process. [DeskTile.cs](DeskTile.cs) manages widget state, timing and layered windows. [TileEditor.cs](TileEditor.cs) and [WidgetArt.cs](WidgetArt.cs) share the desktop drawing code. The artwork is drawn locally with GDI+.

- [win-desktop](crates/win-desktop/src/lib.rs) discovers Explorer's wallpaper layer using the undocumented 0x052C message. On raised desktops it places the child directly below the icon view and above the child WorkerW. On classic desktops it uses the top-level WorkerW behind the icon host. If neither relationship is present it returns an error. Windows updates or an Explorer restart can change this arrangement.
- [render-wgpu](crates/render-wgpu/src/lib.rs) uses DX12 with low-power adapter preference, FIFO presentation and one frame of requested maximum latency. The default 0.75 scale shades 56.25% of native pixels at 24 fps. Valid scales are greater than zero through one. FPS ranges from 1 through 240. Supply a complete WGSL module with `vs_main` and `fs_main`. The vertex stage receives indices 0, 1 and 2, with no vertex buffers. Group 0 binding 0 is a 16-byte uniform `vec4f(seconds, scaled_width, scaled_height, 0)`. See the bundled shader.
- [render-video](crates/render-video/src/lib.rs) loops a silent local video at source timestamps. Use an even-sized, 8-bit SDR BT.709 limited-range H.264, HEVC or AV1 stream. Windows needs the matching Media Foundation codec and a compatible GPU driver. DXVA is requested through the [D3D manager](https://learn.microsoft.com/en-us/windows/win32/medfound/mf-source-reader-d3d-manager). CPU-only samples are rejected. Check the GPU Video Decode engine to verify hardware acceleration on a given driver.
- [daemon](crates/daemon/src/main.rs) runs a Win32 message pump. It checks monitor work areas every 250 ms and checks the power saver flag before rendering. Pausing destroys the affected renderer, detaches the visual and releases its COM objects. This restores the original background. Resuming creates a fresh renderer and restarts media from the beginning.

### Video presentation paths

The default first tries an [IDXGIDecodeSwapChain](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_3/nf-dxgi1_3-idxgifactorymedia-createdecodeswapchainforcompositionsurfacehandle) for compatible decoder texture arrays. It presents the decoded slice directly through a composition surface handle. This avoids an application-level GPU copy. Driver and DWM behavior can still involve other transfers.

A normal flip chain owns its back buffers. It cannot adopt arbitrary Source Reader samples. If direct presentation is unavailable or you specify `--flip`, the renderer tries a two-buffer NV12 FLIP_DISCARD chain. It retries with FLIP_SEQUENTIAL, using the same [media factory and composition surface handle](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_3/nf-dxgi1_3-idxgifactorymedia-createswapchainforcompositionsurfacehandle). This path performs one NV12 GPU-to-GPU copy per frame without CPU readback or an application RGB intermediate. See [present.rs](crates/render-video/src/present.rs).

Occlusion uses disjoint rectangles after subtracting visible, non-minimized, uncloaked application windows. It skips shell backgrounds, taskbars and transparent-style windows. Partial opacity, nonrectangular windows and rounded corners are approximated.

## Memory and bandwidth

The 50 MB engine target depends on the codec, GPU driver, number of displays and the memory counter. The two-slot sample ring limits application-held samples. The decoder reference pool, DWM buffers and driver allocations are additional. Each visible display under `--all` has its own renderer. Prefer a single output and a video encoded at or below display resolution on integrated graphics.

One second after rendering begins the daemon asks Windows to [trim its working set](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-emptyworkingset) once. This evicts eligible resident pages, including code used during startup. Active pages fault back in and a brief stutter is possible. Committed allocations remain. Use `--no-trim` for comparison. The probe reports total and private resident memory at the end, peak working set, and private commit, in decimal MB. Startup peaks can exceed 50 MB.

Measure steady-state memory with the desktop visible and again while paused. In Task Manager compare private working set, total working set, shared GPU memory and GPU engine activity separately. In PowerShell, total resident MB can be sampled with the following command.

```powershell
Get-Process -Name lumen-wall | Select-Object Id, @{Name='ResidentMB'; Expression={[math]::Round($_.WorkingSet64 / 1e6, 1)}}
```

### Local release checks

Nine tests passed, including a hidden Win32 parent with both classic and raised child arrangements. The MSVC build embeds [windows.manifest](windows.manifest) for [layered child window compatibility](https://learn.microsoft.com/en-us/windows/win32/winmsg/using-windows). The following earlier eight-second engine-only runs used the hidden 1080p probe on Intel Arc graphics with the default one-time trim. All figures are decimal MB. The source videos were short synthetic local clips.

| Input | Presentation | Final working set | Peak working set | Private commit |
| --- | --- | ---: | ---: | ---: |
| Drift at 0.75 scale | DX12 | 14.5 | 167.1 | 174.9 |
| H.264 720p | Direct NV12 array | 14.4 | 97.4 | 74.9 |
| H.264 720p with --flip | NV12 flip discard | 14.6 | 102.1 | 75.2 |
| HEVC 360p | NV12 flip discard | 16.8 | 99.6 | 80.0 |
| AV1 360p | NV12 flip discard | 14.8 | 106.2 | 80.3 |

These measurements cover a single hidden renderer. They exclude gallery, preview and widget overhead. They do not establish a 50 MB ceiling. Explorer integration, visible output, tray actions, physical power transitions, multi-monitor behavior and GPU bandwidth were not measured on the live desktop. The AV1 test used a conventional MP4 container. An image-sequence container with modified branding stalled during Media Foundation source opening. Use ordinary seekable video files. Source opening and decoding are synchronous and a stalled codec can delay the tray and pause checks. Some decoders report padded frame dimensions. The renderer uses the negotiated NV12 frame size and does not apply custom display apertures or rotation metadata.

## Credits

The widgets use original vector artwork. The shader collection includes designs inspired by [Shader Wallpapers](https://github.com/TrendCatcher2/shader-wallpapers). Optional video assets stay on the local machine.
