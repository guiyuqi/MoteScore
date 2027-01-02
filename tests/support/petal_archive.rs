use anyhow::Result;
use std::{fs, io::Read, path::Path};

#[path = "dispatch_archive.rs"]
mod dispatch_archive;

/// A recorded study can outlive its release. Compile just the current pack
/// in temporary storage rather than rebuilding the distribution in place.
pub fn verify(folder: &Path, id: &str, source: &[u8], sha: &str) -> Result<()> {
    let name = format!("{id}-1.21.8.zip");
    let legacy = folder.join("legacy").join(&name);
    let artifact = mcfx::pack::compile(source, &format!("fx{id}"))?;
    if !legacy.is_file() {
        // For an undetached recording the release ZIP is the original.
        let current = Path::new("dist").join(name);
        assert_eq!(mcfx::pack::hash(&fs::read(&current)?), sha);
        return artifact.write_zip(&current, true);
    }
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("current.zip"));
            let _ = fs::remove_dir(&self.0);
        }
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "mcfx-archive-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    fs::create_dir(&dir)?;
    let scratch = Scratch(dir);
    let current = scratch.0.join("current.zip");
    artifact.write_zip(&current, false)?;
    artifact.write_zip(&current, true)?;
    original(&legacy, &current, sha)
}

/// Check the exact recorded bytes, then compare every generated function
/// after expanding the 0.78.1 clock. No frame or cleanup command may change.
fn original(legacy: &Path, rebuilt: &Path, sha: &str) -> Result<()> {
    let name_of_pack = legacy.file_name().unwrap().to_str().unwrap();
    // Some early studies recompiled the baseline under a newer version.
    let in_study = |study: &str| {
        legacy
            .ancestors()
            .any(|dir| dir.file_name().is_some_and(|n| n == study))
    };
    let bytes = fs::read(legacy)?;
    assert_eq!(mcfx::pack::hash(&bytes), sha);
    let mut a = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut b = zip::ZipArchive::new(fs::File::open(rebuilt)?)?;
    let mut y: serde_json::Value = serde_json::from_reader(b.by_name("mcfx-manifest.json")?)?;
    let (tick, expanded, routes) = dispatch_archive::expand(&mut b, &mut y)?;
    assert_eq!(a.len() + routes, b.len());
    for i in 0..a.len() {
        let mut file = a.by_index(i)?;
        let name = file.name().to_string();
        let mut old = Vec::new();
        let mut current = Vec::new();
        file.read_to_end(&mut old)?;
        if name == "mcfx-manifest.json" {
            let mut x: serde_json::Value = serde_json::from_slice(&old)?;
            assert_eq!(
                x["compiler_version"],
                match name_of_pack.split('-').next().unwrap() {
                    "willow" | "twig76" | "slow76" | "turn76" | "lend76" | "liu_a" | "liu_b"
                    | "liu_c" => "0.76.0",
                    "kite75" | "silk75" | "line75" | "pair75" | "blank75" | "fin_a" | "fin_b"
                    | "fin_c" => "0.75.0",
                    "yue74" | "yi74" | "line74" | "dash74" | "share74" | "fish_a" | "fish_b"
                    | "fish_c" => "0.74.0",
                    "hui73" | "hua73" | "thin73" | "tip73" | "loan73" | "edge_a" | "edge_b"
                    | "edge_c" => "0.73.0",
                    "yan72" | "lue72" | "dash72" | "flick72" | "pace72" | "swift_a" | "swift_b"
                    | "swift_c" => "0.72.0",
                    "xing71" | "lv71" | "lan_a" | "lan_b" | "lan_c" | "join71" | "gap71"
                    | "edge71" | "rush_b" | "rush_c" => "0.71.0",
                    "dian_c" if in_study("cloud71") && !in_study("pen70") => "0.71.0",
                    "lan70" | "ye70" | "dian_a" | "dian_b" | "dian_c" | "line70" | "press70"
                    | "light70" => "0.70.0",
                    "flow_a" | "flow_c" if in_study("brush69") && !in_study("ink68") => "0.69.0",
                    "dian69" | "bai69" | "koi_a" | "koi_b" | "koi_c" | "red69" | "tri69"
                    | "mist69" | "moon69" => "0.69.0",
                    "koi68" | "solo68" | "flow_a" | "flow_b" | "flow_c" | "ember68" | "trace68"
                    | "cross68" => "0.68.0",
                    "flow67" | "pass67" | "deng_a" | "deng_b" | "deng_c" | "line67" | "queue67"
                    | "meet67" => "0.67.0",
                    "deng66" | "dual66" | "bin_a" | "bin_b" | "bin_c" | "bank66" | "ring66"
                    | "depth66" => "0.66.0",
                    "bin65" | "duo65" | "hua_a" | "hua_b" | "hua_c" | "late65" | "pair65"
                    | "space65" => "0.65.0",
                    "hua64" | "chu64" | "lot_a" | "lot_b" | "lot_c" | "ripple6" | "star64"
                    | "petal64" => "0.64.0",
                    "slian" | "yiban" | "pour_a" | "pour_b" | "pour_c" | "ring63" | "mark63"
                    | "silk63" => "0.63.0",
                    "tingzhu" | "yiqing" | "slip_a" | "slip_b" | "slip_c" | "edge62" | "spin62"
                    | "flow62" => "0.62.0",
                    "yanyu" | "yudi" | "pond_a" | "pond_b" | "pond_c" | "wall61" | "slip61"
                    | "leaf61" => "0.61.0",
                    "xianyue" | "yuebai" | "mz_a" | "mz_b" | "mingzhu" | "lamp59" | "stars59"
                    | "bird59" => "0.59.0",
                    "dianbo" | "yidi" | "xy_a" | "xy_b" | "xy_c" | "spark60" | "rain60"
                    | "veil60" => "0.60.0",
                    "huifeng" | "breeze" | "orbs" | "orbs_a" | "orbs_b" | "wind58" | "leaf58"
                    | "pull58" => "0.58.0",
                    "yuyu" | "shuyu" | "beads" | "beads_a" | "beads_b" | "pop57" | "ember57"
                    | "edge57" => "0.57.0",
                    "luoyu" | "yiling" | "tuzhu_a" | "tuzhu_b" | "tuzhu" => "0.56.0",
                    "liuyu" | "yihen" | "orb_a" | "orb_b" | "orb" => "0.55.0",
                    "luan" | "suling" | "whelp" | "whelp_a" | "whelp_b" => "0.54.0",
                    "glance" | "glanceb" | "crane" | "egret" => "0.53.0",
                    "coil" | "brush" | "tide" | "tide_r" => "0.52.0",
                    "carp" | "carp_n" | "dragon" | "inkline" => "0.51.0",
                    "jin" | "bai" | "wake" | "jin_p" | "bai_p" | "wake_p" => "0.50.0",
                    "shoal" | "koi" | "nectar" => "0.49.0",
                    "starlet" | "eddy" | "aroma" => "0.48.0",
                    "rain" | "twinkle" | "scent" => "0.47.0",
                    "meteor" | "vesper" | "zephyr" => "0.46.0",
                    "ever" | "six" | "gleam" => "0.45.0",
                    "aster" | "bow" | "pearl" => "0.44.0",
                    "crown" | "lune" | "dew" => "0.43.0",
                    "tempo" | "line" | "chime" | "even" => "0.42.0",
                    "reed" | "river" | "drift" | "home" => "0.41.0",
                    "firefly" | "ember" | "stars" => "0.40.0",
                    "gilt" | "fleck" | "scales" => "0.39.0",
                    "pollen" if in_study("firefly") => "0.39.0",
                    "fan" | "silk" | "halo" => "0.38.0",
                    "glint" | "glow" if in_study("fan") => "0.38.0",
                    "glint" | "glow" | "pollen" => "0.37.0",
                    "wing" | "airwing" | "flora" if in_study("glow") => "0.37.0",
                    "wing" | "airwing" | "flora" => "0.36.0",
                    "petal" | "petal_s" => "0.35.0",
                    _ => anyhow::bail!("Missing compiler version for {}", legacy.display()),
                }
            );
            assert_eq!(y["compiler_version"], env!("CARGO_PKG_VERSION"));
            x["compiler_version"] = y["compiler_version"].clone();
            assert_eq!(x, y);
        } else if name == tick {
            assert!(old == expanded, "dispatch changed calls or clock in {name}");
        } else {
            b.by_name(&name)?.read_to_end(&mut current)?;
            assert!(old == current, "old pack mismatch {name}");
        }
    }
    Ok(())
}
