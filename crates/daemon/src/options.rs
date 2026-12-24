use render_wgpu::Settings;
use std::{ffi::OsString, path::PathBuf};
use windows::{
    core::{Error, Result},
    Win32::Foundation::E_INVALIDARG,
};

pub enum Source {
    Shader { code: String, settings: Settings },
    Video { path: PathBuf, prefer_decode: bool },
}
pub struct Options {
    pub source: Source,
    pub all: bool,
    pub probe: bool,
    pub no_trim: bool,
}

fn invalid(s: impl AsRef<str>) -> Error {
    Error::new(E_INVALIDARG, s.as_ref())
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Option<Options>> {
    let (mut video, mut shader) = (None, None);
    let mut settings = Settings::default();
    let mut probe = false;
    let mut no_trim = false;
    let (mut all, mut flip, mut custom) = (false, false, false);
    let mut args = args.peekable();
    while let Some(key) = args.next() {
        let mut value = || args.next().ok_or_else(|| invalid("Missing option value"));
        match key.to_str() {
            Some("--help" | "-h") => {
                println!("lumen-wall [--all] [--shader FILE.wgsl] [--scale 0.75] [--fps 24]\nlumen-wall [--all] --video FILE.mp4 [--flip]\nDefault output is the primary monitor. Use the tray menu to pause or quit.\nAdd --probe for a hidden eight-second test without desktop attachment.\nUse --no-trim to skip the one-time startup working set trim.");
                return Ok(None);
            }
            Some("--video") => video = Some(PathBuf::from(value()?)),
            Some("--shader") => shader = Some(PathBuf::from(value()?)),
            Some("--scale") => {
                settings.render_scale = value()?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| invalid("Invalid scale"))?;
                custom = true;
            }
            Some("--fps") => {
                settings.idle_fps = value()?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| invalid("Invalid fps"))?;
                custom = true;
            }
            Some("--all") => all = true,
            Some("--probe") => probe = true,
            Some("--no-trim") => no_trim = true,
            Some("--flip") => flip = true,
            _ => return Err(invalid(format!("Unknown option {key:?}. Try --help"))),
        }
    }
    let source = if let Some(path) = video {
        if shader.is_some() || custom {
            return Err(invalid("--video cannot use shader options"));
        }
        if !path.is_file() {
            return Err(invalid(format!("Missing local video {}", path.display())));
        }
        Source::Video {
            path: std::env::current_dir()
                .map_err(|e| invalid(e.to_string()))?
                .join(path),
            prefer_decode: !flip,
        }
    } else {
        if flip {
            return Err(invalid("--flip requires --video"));
        }
        let code = match shader {
            Some(path) => std::fs::read_to_string(path).map_err(|e| invalid(e.to_string()))?,
            None => render_wgpu::DEFAULT_SHADER.to_owned(),
        };
        Source::Shader {
            code,
            settings: settings.validate()?,
        }
    };
    Ok(Some(Options {
        source,
        all,
        probe,
        no_trim,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_options_before_startup() {
        for line in [
            "--fps 0",
            "--scale NaN",
            "--scale",
            "--flip",
            "--video a --shader b",
        ] {
            assert!(parse(line.split_whitespace().map(Into::into)).is_err());
        }
    }
}
