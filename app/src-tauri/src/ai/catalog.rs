//! Suggested models for writing Kotlin. Only models with an OSI-approved licence (Apache-2.0 / MIT) are
//! suggested, to keep the whole stack FOSS. Any other Ollama model can still be pulled by name.
//! Sizes are the approximate download sizes of the default quantisation; `min_ram_gb` is what we consider
//! the minimum free memory to run it (model + context) on CPU/RAM; with a GPU the VRAM counts instead.
use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct Suggested {
    pub name: &'static str,
    pub title: &'static str,
    pub license: &'static str,
    pub size_gb: f32,
    pub min_ram_gb: f32,
    pub quality: &'static str,
    pub note: &'static str,
}

pub const SUGGESTED: &[Suggested] = &[
    Suggested { name: "qwen2.5-coder:1.5b", title: "Qwen2.5 Coder 1.5B", license: "Apache-2.0", size_gb: 1.0, min_ram_gb: 4.0, quality: "basic",
        note: "Very small. Simple apps only; expect the standard screens to be used often." },
    Suggested { name: "qwen2.5-coder:7b", title: "Qwen2.5 Coder 7B", license: "Apache-2.0", size_gb: 4.7, min_ram_gb: 8.0, quality: "good",
        note: "Good default for 16 GB machines." },
    Suggested { name: "qwen2.5-coder:14b", title: "Qwen2.5 Coder 14B", license: "Apache-2.0", size_gb: 9.0, min_ram_gb: 14.0, quality: "very good",
        note: "Noticeably fewer build errors than 7B." },
    Suggested { name: "gpt-oss:20b", title: "gpt-oss 20B", license: "Apache-2.0", size_gb: 14.0, min_ram_gb: 18.0, quality: "very good",
        note: "Strong reasoning; fast on modern GPUs (MoE)." },
    Suggested { name: "devstral:24b", title: "Devstral Small 24B", license: "Apache-2.0", size_gb: 14.0, min_ram_gb: 20.0, quality: "excellent",
        note: "Built for software-engineering tasks." },
    Suggested { name: "qwen3-coder:30b", title: "Qwen3 Coder 30B-A3B", license: "Apache-2.0", size_gb: 19.0, min_ram_gb: 24.0, quality: "excellent",
        note: "Mixture-of-experts: large quality, good speed. Best choice with 32 GB+ RAM or a 24 GB GPU." },
    Suggested { name: "qwen2.5-coder:32b", title: "Qwen2.5 Coder 32B", license: "Apache-2.0", size_gb: 20.0, min_ram_gb: 26.0, quality: "excellent",
        note: "Dense 32B: slow without a GPU." },
];

#[derive(Serialize)]
pub struct Recommendation {
    pub model: Suggested,
    pub fits_ram: bool,
    pub fits_disk: bool,
    pub warning: String,
    pub recommended: bool,
}

pub fn recommend(ram_available: u64, ram_total: u64, disk_free: u64) -> Vec<Recommendation> {
    let gb = 1024.0 * 1024.0 * 1024.0;
    let ram = (ram_total as f64 / gb) as f32;
    let avail = (ram_available as f64 / gb) as f32;
    let disk = (disk_free as f64 / gb) as f32;
    let mut out: Vec<Recommendation> = SUGGESTED.iter().map(|m| {
        // RAM is reported a little below the nominal size (7.8 GB on an "8 GB" machine): allow 0.5 GB slack.
        let fits_ram = ram + 0.5 >= m.min_ram_gb;
        let fits_disk = disk >= m.size_gb + 2.0;
        let mut warning = String::new();
        if !fits_ram {
            warning = format!("Needs about {:.0} GB RAM; this computer has {:.1} GB.", m.min_ram_gb, ram);
        } else if avail + 0.5 < m.min_ram_gb {
            warning = format!("Only {avail:.0} GB RAM is free right now; close other programs before generating.");
        }
        if !fits_disk {
            warning.push_str(&format!(" Not enough disk space: needs {:.0} GB, {disk:.0} GB free.", m.size_gb + 2.0));
        }
        Recommendation { model: m.clone(), fits_ram, fits_disk, warning: warning.trim().to_string(), recommended: false }
    }).collect();
    if let Some(best) = out.iter_mut().rev().find(|r| r.fits_ram && r.fits_disk) {
        best.recommended = true;
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn picks_largest_that_fits() {
        let gb = 1024u64 * 1024 * 1024;
        let r = super::recommend(12 * gb, 16 * gb, 100 * gb);
        let best = r.iter().find(|x| x.recommended).unwrap();
        assert_eq!(best.model.name, "qwen2.5-coder:14b");
        let r = super::recommend(gb, 2 * gb, 100 * gb);
        assert!(r.iter().all(|x| !x.recommended));
    }
}
