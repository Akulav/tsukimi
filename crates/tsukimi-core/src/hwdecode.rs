//! Which graphics hardware will decode video, found at run time.
//!
//! Playback runs in the system webview (hls.js feeding Media Source Extensions), so the browser engine
//! does the decoding and picks the hardware path on its own: WebView2 (Chromium) uses D3D11 video
//! decoding on Windows, which runs on NVIDIA's NVDEC, AMD's VCN (AMF) or Intel's Quick Sync; WebKitGTK
//! uses GStreamer's VA-API elements on Linux; WKWebView uses VideoToolbox on macOS. Each falls back to
//! software decoding by itself. This module tells the user which path applies, and on Linux whether the
//! GStreamer VA-API plugin is there at all (without it every frame is decoded on the CPU).

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Apple,
    Other,
}

impl Vendor {
    pub fn from_pci(id: u32) -> Self {
        match id {
            0x10de => Vendor::Nvidia,
            0x1002 | 0x1022 => Vendor::Amd,
            0x8086 => Vendor::Intel,
            0x106b => Vendor::Apple,
            _ => Vendor::Other,
        }
    }

    /// The vendor's video decode engine.
    pub fn engine(self) -> &'static str {
        match self {
            Vendor::Nvidia => "NVDEC",
            Vendor::Amd => "VCN (AMF)",
            Vendor::Intel => "Quick Sync",
            Vendor::Apple => "Apple media engine",
            Vendor::Other => "GPU",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub vendor: Vendor,
}

/// What the Settings page shows about video decoding.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoDecode {
    pub gpus: Vec<Gpu>,
    /// The API the webview decodes with ("D3D11 (DXVA)", "VA-API", "VideoToolbox").
    pub api: &'static str,
    /// The engine that will most likely do the work, e.g. "NVDEC on NVIDIA GeForce RTX 4060".
    pub engine: Option<String>,
    /// Hardware decoding is expected to work (`false`: software decoding on the CPU).
    pub hardware: bool,
    /// Something the user can do about it, when there is one.
    pub hint: Option<String>,
}

/// GPUs of this computer: the Display adapter class in the registry.
#[cfg(windows)]
pub fn gpus() -> Vec<Gpu> {
    use std::process::Command;
    // `reg query` keeps this dependency-free; it runs once, in the background.
    const CLASS: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let mut cmd = Command::new("reg");
    cmd.args(["query", CLASS, "/s", "/v", "MatchingDeviceId"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let ids = cmd.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut desc = Command::new("reg");
    desc.args(["query", CLASS, "/s", "/v", "DriverDesc"]);
    {
        use std::os::windows::process::CommandExt;
        desc.creation_flags(0x0800_0000);
    }
    let names = desc.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    parse_reg(&ids, &names)
}

/// Pairs `MatchingDeviceId` and `DriverDesc` values of the same adapter key (`reg query` output).
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_reg(ids: &str, names: &str) -> Vec<Gpu> {
    fn values(text: &str, name: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut key = String::new();
        for line in text.lines() {
            if line.starts_with("HKEY_") {
                key = line.trim().to_string();
            } else if let Some(rest) = line.trim().strip_prefix(name) {
                if let Some(v) = rest.trim().strip_prefix("REG_SZ") {
                    out.push((key.clone(), v.trim().to_string()));
                }
            }
        }
        out
    }
    let names = values(names, "DriverDesc");
    let mut gpus: Vec<Gpu> = Vec::new();
    for (key, id) in values(ids, "MatchingDeviceId") {
        let id = id.to_ascii_lowercase();
        let Some(ven) = id.split("ven_").nth(1).and_then(|v| u32::from_str_radix(v.get(..4)?, 16).ok()) else {
            continue; // not a PCI adapter (basic display, remote desktop)
        };
        let Some((_, name)) = names.iter().find(|(k, _)| *k == key) else { continue };
        let gpu = Gpu { name: name.clone(), vendor: Vendor::from_pci(ven) };
        if !gpus.iter().any(|g| g.name == gpu.name) {
            gpus.push(gpu);
        }
    }
    gpus
}

#[cfg(target_os = "linux")]
pub fn gpus() -> Vec<Gpu> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir("/sys/class/drm") else { return out };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let read = |f: &str| std::fs::read_to_string(e.path().join("device").join(f)).ok();
        let Some(ven) = read("vendor").and_then(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
        else {
            continue;
        };
        let vendor = Vendor::from_pci(ven);
        let dev = read("device").map(|s| s.trim().trim_start_matches("0x").to_string()).unwrap_or_default();
        out.push(Gpu { name: format!("{vendor:?} GPU ({dev})"), vendor });
    }
    out
}

#[cfg(target_os = "macos")]
pub fn gpus() -> Vec<Gpu> {
    vec![Gpu { name: "Apple GPU".into(), vendor: Vendor::Apple }]
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn gpus() -> Vec<Gpu> {
    Vec::new()
}

impl Gpu {
    /// Graphics built into the CPU (Intel UHD/Iris, AMD APUs) rather than a separate card.
    pub fn integrated(&self) -> bool {
        let n = self.name.to_ascii_lowercase();
        match self.vendor {
            Vendor::Intel => {
                !(n.contains("arc(tm) a") || n.contains("arc(tm) b") || n.contains("arc a") || n.contains("arc b"))
            }
            Vendor::Amd => {
                n.contains("radeon(tm) graphics")
                    || n.contains("radeon graphics")
                    || (n.contains("vega") && !n.contains("rx"))
            }
            Vendor::Nvidia => false,
            Vendor::Apple | Vendor::Other => true,
        }
    }
}

/// The GPU that decodes: a dedicated card if there is one (the webview usually picks the same),
/// else the built-in graphics.
fn decoder(gpus: &[Gpu]) -> Option<&Gpu> {
    gpus.iter()
        .find(|g| g.vendor != Vendor::Other && !g.integrated())
        .or_else(|| gpus.iter().find(|g| g.vendor != Vendor::Other))
}

/// Whether GStreamer's VA-API plugin is installed (Linux): WebKitGTK decodes on the GPU only with it.
#[cfg(target_os = "linux")]
fn gst_va_plugin() -> bool {
    let dirs = [
        "/usr/lib/x86_64-linux-gnu/gstreamer-1.0",
        "/usr/lib64/gstreamer-1.0",
        "/usr/lib/gstreamer-1.0",
        "/usr/local/lib/gstreamer-1.0",
    ];
    dirs.iter().any(|d| {
        ["libgstva.so", "libgstvaapi.so", "libgstnvcodec.so"].iter().any(|f| std::path::Path::new(d).join(f).exists())
    })
}

/// Nothing known (detection failed).
pub fn detect_none() -> VideoDecode {
    VideoDecode { gpus: Vec::new(), api: "unknown", engine: None, hardware: false, hint: None }
}

/// Detect the decode path (cheap: run once in the background).
pub fn detect() -> VideoDecode {
    let gpus = gpus();
    let dec = decoder(&gpus);
    let engine = dec.map(|g| format!("{} on {}", g.vendor.engine(), g.name));
    #[cfg(windows)]
    let (api, hardware, hint) = (
        "D3D11 video decoding (WebView2)",
        dec.is_some(),
        dec.is_none().then(|| "No graphics driver found: video is decoded on the CPU.".to_string()),
    );
    #[cfg(target_os = "linux")]
    let (api, hardware, hint) = {
        let plugin = gst_va_plugin();
        let hint = match (dec, plugin) {
            (None, _) => Some("No GPU found: video is decoded on the CPU.".to_string()),
            (Some(_), false) => Some(
                "Install GStreamer's VA-API plugin (gstreamer1.0-plugins-bad / gst-plugins-bad) to decode video on the GPU."
                    .to_string(),
            ),
            (Some(g), true) if g.vendor == Vendor::Nvidia => {
                Some("NVIDIA decodes through VA-API only with nvidia-vaapi-driver installed.".to_string())
            }
            _ => None,
        };
        ("VA-API (GStreamer, WebKitGTK)", dec.is_some() && plugin, hint)
    };
    #[cfg(target_os = "macos")]
    let (api, hardware, hint) = ("VideoToolbox (WKWebView)", true, None);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let (api, hardware, hint) = ("software", false, None);
    VideoDecode { gpus, api, engine, hardware, hint }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_reg_query_output() {
        let key =
            r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000";
        let key2 =
            r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0001";
        let ids = format!(
            "\n{key}\n    MatchingDeviceId    REG_SZ    pci\\ven_10de&dev_2882\n\n{key2}\n    MatchingDeviceId    REG_SZ    root\\basicdisplay\n"
        );
        let names = format!(
            "\n{key}\n    DriverDesc    REG_SZ    NVIDIA GeForce RTX 4060\n\n{key2}\n    DriverDesc    REG_SZ    Microsoft Basic Display Adapter\n"
        );
        let g = parse_reg(&ids, &names);
        assert_eq!(g.len(), 1, "the basic display adapter is not a GPU");
        assert_eq!(g[0].vendor, Vendor::Nvidia);
        assert_eq!(g[0].name, "NVIDIA GeForce RTX 4060");
    }

    #[test]
    fn prefers_the_dedicated_decoder() {
        let gpus = vec![
            Gpu { name: "Intel UHD".into(), vendor: Vendor::Intel },
            Gpu { name: "RTX".into(), vendor: Vendor::Nvidia },
        ];
        assert_eq!(decoder(&gpus).unwrap().vendor, Vendor::Nvidia);
        let amd = vec![
            Gpu { name: "AMD Radeon(TM) Graphics".into(), vendor: Vendor::Amd },
            Gpu { name: "AMD Radeon RX 9070 XT".into(), vendor: Vendor::Amd },
        ];
        assert_eq!(decoder(&amd).unwrap().name, "AMD Radeon RX 9070 XT", "the card, not the APU");
        assert_eq!(Vendor::Amd.engine(), "VCN (AMF)");
    }

    #[test]
    fn detects_without_panicking() {
        let d = detect();
        assert!(!d.api.is_empty());
    }
}
