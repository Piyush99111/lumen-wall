use std::{ffi::c_void, mem::size_of};
use windows::{
    core::{Error, Result, BOOL},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Occluded,
}

#[derive(Clone, Debug)]
pub struct Monitor {
    pub bounds: RECT,
    pub work: RECT,
    pub visibility: Visibility,
}

impl Monitor {
    pub fn primary(&self) -> bool {
        self.bounds.left == 0 && self.bounds.top == 0
    }
}

fn area(r: &RECT) -> i64 {
    (i64::from(r.right) - i64::from(r.left)).max(0)
        * (i64::from(r.bottom) - i64::from(r.top)).max(0)
}

struct Region {
    monitor: Monitor,
    fragments: Vec<RECT>,
    scratch: Vec<RECT>,
}
impl Region {
    fn new(bounds: RECT, work: RECT) -> Self {
        let visibility = if area(&work) == 0 {
            Visibility::Occluded
        } else {
            Visibility::Visible
        };
        Self {
            monitor: Monitor {
                bounds,
                work,
                visibility,
            },
            fragments: vec![work],
            scratch: Vec::new(),
        }
    }

    // Split only the remaining disjoint rectangles. Overlap is never counted twice.
    fn subtract(&mut self, cut: RECT) {
        if self.monitor.visibility == Visibility::Occluded {
            return;
        }
        for r in self.fragments.drain(..) {
            let l = r.left.max(cut.left);
            let t = r.top.max(cut.top);
            let b = r.bottom.min(cut.bottom);
            let h = r.right.min(cut.right);
            if l >= h || t >= b {
                self.scratch.push(r);
                continue;
            }
            for part in [
                RECT { bottom: t, ..r },
                RECT { top: b, ..r },
                RECT {
                    right: l,
                    top: t,
                    bottom: b,
                    ..r
                },
                RECT {
                    left: h,
                    top: t,
                    bottom: b,
                    ..r
                },
            ] {
                if area(&part) > 0 {
                    self.scratch.push(part);
                }
            }
        }
        std::mem::swap(&mut self.fragments, &mut self.scratch);
        let remaining: i64 = self.fragments.iter().map(area).sum();
        if remaining * 20 < area(&self.monitor.work) {
            self.monitor.visibility = Visibility::Occluded;
        }
    }
}

struct Scan {
    regions: Vec<Region>,
    error: Option<Error>,
}

unsafe extern "system" fn visit_monitor(id: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    let scan = &mut *(data.0 as *mut Scan);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if let Err(e) = GetMonitorInfoW(id, &mut info).ok() {
        scan.error = Some(e);
        return false.into();
    }
    scan.regions.push(Region::new(info.rcMonitor, info.rcWork));
    true.into()
}

unsafe fn covering_rect(hwnd: HWND) -> Option<RECT> {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return None;
    }
    let mut name = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut name) as usize;
    if [
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
    ]
    .iter()
    .any(|s| name[..len].iter().copied().eq(s.encode_utf16()))
    {
        return None;
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TRANSPARENT.0 != 0 {
        return None;
    }
    let mut cloaked = 0u32;
    // A transient window may disappear during enumeration. Ignore just that HWND.
    DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut _ as *mut c_void,
        4,
    )
    .ok()?;
    if cloaked != 0 {
        return None;
    }
    let mut r = RECT::default();
    DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut r as *mut _ as *mut c_void,
        size_of::<RECT>() as u32,
    )
    .or_else(|_| GetWindowRect(hwnd, &mut r))
    .ok()?;
    Some(r)
}

unsafe extern "system" fn visit_window(hwnd: HWND, data: LPARAM) -> BOOL {
    let scan = &mut *(data.0 as *mut Scan);
    if scan
        .regions
        .iter()
        .any(|r| r.monitor.visibility == Visibility::Visible)
    {
        if let Some(rect) = covering_rect(hwnd) {
            for region in &mut scan.regions {
                region.subtract(rect);
            }
        }
    }
    true.into()
}

/// Enumerate each window once for all monitors. Use physical pixels (per-monitor DPI awareness).
pub fn monitors() -> Result<Vec<Monitor>> {
    let mut scan = Scan {
        regions: Vec::new(),
        error: None,
    };
    let data = LPARAM(&mut scan as *mut Scan as isize);
    // Both calls complete synchronously, so the callback context stays live.
    unsafe {
        let status = EnumDisplayMonitors(None, None, Some(visit_monitor), data);
        if let Some(e) = scan.error.take() {
            return Err(e);
        }
        status.ok()?;
        EnumWindows(Some(visit_window), data)?;
    }
    Ok(scan.regions.into_iter().map(|r| r.monitor).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }
    #[test]
    fn exactly_five_percent_is_visible() {
        let mut r = Region::new(rect(0, 0, 100, 120), rect(0, 0, 100, 100));
        r.subtract(rect(-10, -5, 95, 105));
        r.subtract(rect(0, 0, 80, 100));
        assert_eq!(r.monitor.visibility, Visibility::Visible);
        r.subtract(rect(95, 0, 96, 1));
        assert_eq!(r.monitor.visibility, Visibility::Occluded);
    }
    #[test]
    fn spanning_windows_clip_independently() {
        let left = rect(-100, 0, 0, 100);
        let right = rect(0, 0, 100, 100);
        let (mut a, mut b) = (Region::new(left, left), Region::new(right, right));
        for r in [&mut a, &mut b] {
            r.subtract(rect(-99, 0, 30, 100));
            r.subtract(rect(20, 0, 92, 100));
        }
        assert_eq!(a.monitor.visibility, Visibility::Occluded);
        assert_eq!(b.monitor.visibility, Visibility::Visible);
    }
    #[test]
    fn interior_cut_leaves_four_disjoint_parts() {
        let work = rect(0, 0, 100, 100);
        let mut r = Region::new(work, work);
        for _ in 0..3 {
            r.subtract(rect(10, 10, 90, 90));
        }
        assert_eq!(r.fragments.len(), 4);
        assert_eq!(r.fragments.iter().map(area).sum::<i64>(), 3600);
    }
}
