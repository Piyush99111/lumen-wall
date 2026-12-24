//! Thread-bound desktop and DirectComposition resources for Windows 11.
mod coverage;
pub use coverage::{monitors, Monitor, Visibility};

use std::{marker::PhantomData, rc::Rc};
use windows::{
    core::{w, Error, IUnknown, Interface, Result, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{DirectComposition::*, Gdi::ScreenToClient},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};
use windows_numerics::Matrix3x2;

const CLASS: PCWSTR = w!("LumenWall.Composition");
const VIEW: PCWSTR = w!("SHELLDLL_DefView");
const WORKER: PCWSTR = w!("WorkerW");

/// The icon view and wallpaper are siblings on raised desktops. On older
/// desktops the wallpaper host is a top-level sibling of the view's parent.
pub struct Desktop {
    parent: HWND,
    after: HWND,
    _thread: PhantomData<Rc<()>>,
}

fn child(parent: HWND, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(Some(parent), None, class, None).ok() }
}

impl Desktop {
    pub fn connect() -> Result<Self> {
        unsafe {
            let prog = FindWindowW(w!("Progman"), None)?;
            SetLastError(ERROR_SUCCESS);
            if SendMessageTimeoutW(
                prog,
                0x052C,
                WPARAM(0xD),
                LPARAM(1),
                SMTO_NORMAL,
                1000,
                None,
            )
            .0 == 0
            {
                let code = GetLastError();
                return Err(if code == ERROR_SUCCESS {
                    ERROR_TIMEOUT
                } else {
                    code
                }
                .into());
            }
            if let Some(view) = child(prog, VIEW) {
                if FindWindowExW(Some(prog), Some(view), WORKER, None).is_ok() {
                    return Ok(Self {
                        parent: prog,
                        after: view,
                        _thread: PhantomData,
                    });
                }
            }
            // Search in z order, including the case where Progman owns DefView.
            let mut top = GetTopWindow(None).ok();
            while let Some(parent) = top {
                if child(parent, VIEW).is_some() {
                    if let Ok(back) = FindWindowExW(None, Some(parent), WORKER, None) {
                        if child(back, VIEW).is_none() {
                            return Ok(Self {
                                parent: back,
                                after: HWND_TOP,
                                _thread: PhantomData,
                            });
                        }
                    }
                }
                top = GetWindow(parent, GW_HWNDNEXT).ok();
            }
            Err(Error::new(
                E_FAIL,
                "Explorer has no behind-icons wallpaper layer",
            ))
        }
    }

    pub fn alive(&self) -> bool {
        unsafe {
            IsWindow(Some(self.parent)).as_bool()
                && (self.after == HWND_TOP || IsWindow(Some(self.after)).as_bool())
        }
    }

    pub fn attach(&self, monitor: &Monitor) -> Result<Layer> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = WNDCLASSW {
                hInstance: instance,
                lpszClassName: CLASS,
                lpfnWndProc: Some(window_proc),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(Error::from_thread());
            }
            let bounds = monitor.bounds;
            let mut origin = POINT {
                x: bounds.left,
                y: bounds.top,
            };
            ScreenToClient(self.parent, &mut origin).ok()?;
            let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
            let mut style = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP;
            let raised = self.after != HWND_TOP;
            if raised {
                style |= WS_EX_LAYERED;
            }
            let window = Window(CreateWindowExW(
                style,
                CLASS,
                w!("lumen-wall"),
                WS_CHILD | WS_CLIPSIBLINGS,
                origin.x,
                origin.y,
                width,
                height,
                Some(self.parent),
                None,
                Some(instance),
                None,
            )?);
            if raised {
                SetLayeredWindowAttributes(window.0, COLORREF(0), 255, LWA_ALPHA).map_err(|e| {
                    Error::new(e.code(), format!("SetLayeredWindowAttributes failed, {e}"))
                })?;
            }
            SetWindowPos(
                window.0,
                Some(self.after),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )?;
            Layer::bind(window, width, height)
        }
    }
}

impl Layer {
    /// Host a preview in the panel provided by the launcher.
    pub fn preview(parent: isize) -> Result<Self> {
        unsafe {
            let host = HWND(parent as *mut _);
            if !IsWindow(Some(host)).as_bool() {
                return Err(E_INVALIDARG.into());
            }
            let mut bounds = RECT::default();
            GetClientRect(host, &mut bounds)?;
            let child = Window(CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                w!("STATIC"),
                w!("Drift preview"),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                bounds.right,
                bounds.bottom,
                Some(host),
                None,
                None,
                None,
            )?);
            Self::bind(child, bounds.right, bounds.bottom)
        }
    }
    /// Hidden 1080p test target. No Explorer messages or desktop modifications.
    pub fn probe() -> Result<Self> {
        unsafe {
            let window = Window(CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                w!("STATIC"),
                w!("lumen-wall probe"),
                WS_POPUP,
                0,
                0,
                1920,
                1080,
                None,
                None,
                None,
                None,
            )?);
            Self::bind(window, 1920, 1080)
        }
    }

    fn bind(window: Window, width: i32, height: i32) -> Result<Self> {
        unsafe {
            // No drawing surfaces are allocated by DComp itself. The renderers
            // supply DXGI content, so no second D3D device is needed here.
            let desktop: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
            let device: IDCompositionDevice = desktop.cast()?;
            let target = device.CreateTargetForHwnd(window.0, true)?;
            let visual = device.CreateVisual()?;
            target.SetRoot(&visual)?;
            device.Commit()?;
            Ok(Layer {
                visual,
                target,
                device,
                window,
                size: (width as u32, height as u32),
            })
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCHITTEST {
        LRESULT(HTTRANSPARENT as isize)
    } else {
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(Some(self.0)).as_bool() {
                if let Err(e) = DestroyWindow(self.0) {
                    eprintln!("DestroyWindow failed, {e}");
                }
            }
        }
    }
}

/// Field order releases composition objects before destroying their HWND.
pub struct Layer {
    visual: IDCompositionVisual,
    target: IDCompositionTarget,
    device: IDCompositionDevice,
    window: Window,
    size: (u32, u32),
}

impl Layer {
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
    pub fn visual(&self) -> &IDCompositionVisual {
        &self.visual
    }
    pub fn device(&self) -> &IDCompositionDevice {
        &self.device
    }
    pub fn alive(&self) -> bool {
        unsafe { IsWindow(Some(self.window.0)).as_bool() }
    }

    /// Call after SetContent or wgpu Surface::configure. DWM scales on composition.
    pub fn commit(&self, width: u32, height: u32) -> Result<()> {
        if width == 0 || height == 0 {
            return Err(E_INVALIDARG.into());
        }
        let scale = Matrix3x2 {
            M11: self.size.0 as f32 / width as f32,
            M22: self.size.1 as f32 / height as f32,
            ..Default::default()
        };
        unsafe {
            self.visual.SetTransform2(&scale)?;
            self.device.Commit()
        }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            for result in [
                self.visual.SetContent(None::<&IUnknown>),
                self.target.SetRoot(None::<&IDCompositionVisual>),
                self.device.Commit(),
            ] {
                if let Err(e) = result {
                    eprintln!("DirectComposition detach failed, {e}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_parent_supports_classic_and_raised_children() -> Result<()> {
        // Simulate the two Explorer z-orders without touching the actual desktop.
        unsafe {
            let host = Window(CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                320,
                180,
                None,
                None,
                None,
                None,
            )?);
            let view = Window(CreateWindowExW(
                WS_EX_LAYERED,
                w!("STATIC"),
                None,
                WS_CHILD,
                0,
                0,
                320,
                180,
                Some(host.0),
                None,
                None,
                None,
            )?);
            let bounds = RECT {
                left: 0,
                top: 0,
                right: 320,
                bottom: 180,
            };
            let monitor = Monitor {
                bounds,
                work: bounds,
                visibility: Visibility::Visible,
            };
            for after in [HWND_TOP, view.0] {
                let desktop = Desktop {
                    parent: host.0,
                    after,
                    _thread: PhantomData,
                };
                let layer = desktop.attach(&monitor)?;
                layer.commit(240, 135)?;
                assert!(layer.alive());
                assert_eq!(layer.size(), (320, 180));
                if after == view.0 {
                    assert_eq!(GetWindow(view.0, GW_HWNDNEXT)?, layer.window.0);
                }
                let handle = layer.window.0;
                drop(layer);
                assert!(!IsWindow(Some(handle)).as_bool());
            }
        }
        Ok(())
    }
}
