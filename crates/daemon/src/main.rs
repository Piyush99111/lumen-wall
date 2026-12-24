//! Single-threaded Win32 message pump. No background render or polling threads.
mod options;

use options::{Options, Source};
use std::time::{Duration, Instant};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use win_desktop::{monitors, Desktop, Monitor, Visibility};
use windows::{
    core::{Error, Result},
    Win32::{
        Foundation::*,
        System::{Com::*, Power::*, ProcessStatus::*, Threading::GetCurrentProcess},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

const TICK: Duration = Duration::from_millis(250);
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn saver() -> Result<bool> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        GetSystemPowerStatus(&mut status)?;
    }
    Ok(status.SystemStatusFlag & 1 != 0)
}

fn failure(e: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, e.to_string())
}

struct Tray {
    _icon: TrayIcon,
    pause: MenuItem,
    quit: MenuItem,
}
impl Tray {
    fn new() -> Result<Self> {
        let menu = Menu::new();
        let pause = MenuItem::new("Pause", true, None);
        let quit = MenuItem::new("Quit lumen-wall", true, None);
        menu.append_items(&[&pause, &quit]).map_err(failure)?;
        let mut rgba = Vec::with_capacity(32 * 32 * 4);
        for y in -16i32..16 {
            for x in -16i32..16 {
                let r = x * x + y * y;
                rgba.extend_from_slice(if r < 55 {
                    &[255, 245, 190, 255]
                } else if r <= 205 {
                    &[28, 152, 159, 255]
                } else {
                    &[0, 0, 0, 0]
                });
            }
        }
        // Ignore hover events rather than growing the default unbounded queue.
        TrayIconEvent::set_event_handler(Some(|_| {}));
        let icon = TrayIconBuilder::new()
            .with_tooltip("lumen-wall")
            .with_menu(Box::new(menu))
            .with_icon(Icon::from_rgba(rgba, 32, 32).map_err(failure)?)
            .build()
            .map_err(failure)?;
        Ok(Self {
            _icon: icon,
            pause,
            quit,
        })
    }
}

enum Active {
    Video(Box<render_video::Player>),
    Shader(Box<render_wgpu::Renderer>),
}
impl Active {
    fn open(source: &Source, desktop: &Desktop, monitor: &Monitor) -> Result<Self> {
        Self::bind(source, desktop.attach(monitor)?)
    }
    fn bind(source: &Source, layer: win_desktop::Layer) -> Result<Self> {
        Ok(match source {
            Source::Video {
                path,
                prefer_decode,
            } => Self::Video(Box::new(render_video::Player::new(
                layer,
                path,
                *prefer_decode,
            )?)),
            Source::Shader { code, settings } => Self::Shader(Box::new(
                render_wgpu::Renderer::new(layer, *settings, code)?,
            )),
        })
    }
    fn alive(&self) -> bool {
        match self {
            Self::Video(p) => p.alive(),
            Self::Shader(p) => p.alive(),
        }
    }
    fn deadline(&self) -> Instant {
        match self {
            Self::Video(p) => p.deadline(),
            Self::Shader(p) => p.deadline(),
        }
    }
    fn draw(&mut self) -> Result<()> {
        match self {
            Self::Video(p) => p.draw(),
            Self::Shader(p) => p.draw(),
        }
    }
}

fn wanted(m: &Monitor, all: bool) -> bool {
    (all || m.primary()) && m.visibility == Visibility::Visible
}

#[derive(Default)]
struct Engine {
    active: Vec<(RECT, Active)>,
    desktop: Option<Desktop>,
}
impl Engine {
    fn pause(&mut self) {
        // Drop the COM graph synchronously. No queued render worker can present.
        self.active.clear();
        self.desktop = None;
    }

    fn update(&mut self, options: &Options) -> Result<()> {
        if self.desktop.as_ref().is_some_and(|d| !d.alive()) {
            self.pause();
        }
        let screens = monitors()?;
        self.active.retain(|(bounds, active)| {
            active.alive()
                && screens
                    .iter()
                    .any(|m| m.bounds == *bounds && wanted(m, options.all))
        });
        for m in screens.iter().filter(|m| wanted(m, options.all)) {
            if self.active.iter().any(|(bounds, _)| *bounds == m.bounds) {
                continue;
            }
            if self.desktop.is_none() {
                self.desktop = Some(Desktop::connect()?);
            }
            let desktop = self.desktop.as_ref().ok_or(E_UNEXPECTED)?;
            self.active
                .push((m.bounds, Active::open(&options.source, desktop, m)?));
        }
        Ok(())
    }
}

/// Release startup-only pages from shader compilation and codec discovery once.
/// This is a residency hint, not a cap. Repeated trimming causes paging stalls.
struct Startup {
    began: Option<Instant>,
    done: bool,
}
impl Startup {
    fn new(options: &Options) -> Self {
        Self {
            began: None,
            done: options.no_trim,
        }
    }
    fn after_draw(&mut self) {
        if self.done {
            return;
        }
        let began = self.began.get_or_insert_with(Instant::now);
        if began.elapsed() >= Duration::from_secs(1) {
            self.done = true;
            if let Err(e) = unsafe { K32EmptyWorkingSet(GetCurrentProcess()).ok() } {
                eprintln!("Optional startup working set trim failed, {e}");
            }
        }
    }
}

fn memory_report() -> Result<()> {
    let mut stats = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        ..Default::default()
    };
    unsafe {
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            std::ptr::from_mut(&mut stats).cast(),
            stats.cb,
        )
        .ok()?;
    }
    println!("Total working set {:.1} MB, private working set {:.1} MB, peak working set {:.1} MB, private commit {:.1} MB",
        stats.WorkingSetSize as f64 / 1e6, stats.PrivateWorkingSetSize as f64 / 1e6,
        stats.PeakWorkingSetSize as f64 / 1e6, stats.PrivateUsage as f64 / 1e6);
    Ok(())
}

fn run(options: Options) -> Result<()> {
    let mut startup = Startup::new(&options);
    let tray = Tray::new()?;
    let mut engine = Engine::default();
    let mut tick = Instant::now();
    let mut paused = false;
    loop {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                if matches!(msg.message, WM_DISPLAYCHANGE | WM_POWERBROADCAST) {
                    tick = Instant::now();
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == *tray.quit.id() {
                return Ok(());
            }
            if event.id == *tray.pause.id() {
                paused = !paused;
                tray.pause.set_text(if paused { "Resume" } else { "Pause" });
                tick = Instant::now();
            }
        }
        let now = Instant::now();
        if now >= tick {
            if paused || saver()? {
                engine.pause();
            } else {
                engine.update(&options)?;
            }
            tick = Instant::now() + TICK;
        }
        let mut wake = tick;
        let mut stop = false;
        for (_, active) in &mut engine.active {
            if Instant::now() >= tick {
                break;
            }
            if Instant::now() >= active.deadline() {
                // Recheck before rendering, including after a synchronous MF read.
                if saver()? {
                    stop = true;
                    break;
                }
                active.draw()?;
                startup.after_draw();
            }
            wake = wake.min(active.deadline());
        }
        if stop {
            engine.pause();
            wake = tick;
        }
        let timeout = wake
            .saturating_duration_since(Instant::now())
            .as_nanos()
            .div_ceil(1_000_000) as u32;
        if timeout > 0
            && unsafe {
                MsgWaitForMultipleObjectsEx(None, timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            } == WAIT_FAILED
        {
            return Err(Error::from_thread());
        }
    }
}

fn main() -> Result<()> {
    let Some(options) = options::parse(std::env::args_os().skip(1))? else {
        return Ok(());
    };
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    }
    let _apartment = Apartment;
    if let Ok(value) = std::env::var("LUMEN_PREVIEW") {
        let handle = value.parse().map_err(failure)?;
        let mut player = Active::bind(&options.source, win_desktop::Layer::preview(handle)?)?;
        let mut startup = Startup::new(&options);
        while player.alive() {
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        return Ok(());
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if saver()? {
                return Err(failure("Energy saver is enabled"));
            }
            player.draw()?;
            startup.after_draw();
            std::thread::sleep(
                player
                    .deadline()
                    .saturating_duration_since(Instant::now())
                    .min(TICK),
            );
        }
        return Ok(());
    }
    if options.probe {
        let mut player = Active::bind(&options.source, win_desktop::Layer::probe()?)?;
        let mut startup = Startup::new(&options);
        let end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end {
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if saver()? {
                return Err(failure("Battery saver is enabled"));
            }
            player.draw()?;
            startup.after_draw();
            std::thread::sleep(
                player
                    .deadline()
                    .min(end)
                    .saturating_duration_since(Instant::now()),
            );
        }
        memory_report()?;
        println!("Completed the hidden 1080p renderer probe.");
        return Ok(());
    }
    run(options)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn covered_output_stays_off_in_all_modes() {
        let mut m = Monitor {
            bounds: RECT {
                left: -1920,
                ..Default::default()
            },
            work: RECT::default(),
            visibility: Visibility::Visible,
        };
        assert!(!wanted(&m, false));
        assert!(wanted(&m, true));
        m.visibility = Visibility::Occluded;
        assert!(!wanted(&m, true));
        m.bounds.left = 0;
        assert!(!wanted(&m, false));
    }
}
