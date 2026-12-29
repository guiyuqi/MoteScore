//! Match supplied playback rows to the same source and build. The server
//! does not receive the ZIP, so it cannot attest the supplied plan's digest.
use super::super::Source;
use super::{BTreeSet, V};
use anyhow::{Context, Result, ensure};
use mcfx::{
    effect::Effect,
    quality::{Band, totals},
};
use serde_json::json;

fn key(row: &V, name: &str) -> Result<String> {
    let id = row[name]
        .as_str()
        .with_context(|| format!("missing {name}"))?;
    ensure!(
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
        "invalid {name}"
    );
    Ok(id.into())
}

pub(super) fn review(src: &Source, bytes: &[u8], args: &V) -> Result<V> {
    let m = &args["manifest"];
    let pack = &args["pack"];
    let digest = pack["sha256"].as_str().context("pack.sha256 required")?;
    ensure!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid pack SHA-256"
    );
    ensure!(
        m["id"] == src.id
            && pack["id"] == src.id
            && m["input_sha256"] == src.stamp.resolved
            && m["minecraft_version"] == "1.21.8"
            && m["compiler_version"] == env!("CARGO_PKG_VERSION")
            && m["stats"]["deployment"] == json!(src.policy),
        "manifest source, policy, compiler or game version mismatch"
    );
    let mut fx = Effect::parse(bytes)?;
    fx.set_output(&src.policy, Band::Near)?;
    let loads = fx.load_profile().context("near profile unavailable")?;
    let totals = totals(loads);
    ensure!(
        m["duration_ticks"] == loads.len()
            && pack["duration"] == loads.len()
            && pack["loop"] == false
            && m["loop"] == false,
        "expected one non-looping playback with matching duration"
    );
    for k in ["peak_sites", "particle_commands"] {
        ensure!(
            pack["costs"][k] == totals[k] && m["stats"][k] == totals[k],
            "pack or manifest differs from near prediction ({k})"
        );
    }
    let expected = totals["particle_commands"]
        .as_u64()
        .context("expected commands")?;
    let runs = args["runs"]
        .as_array()
        .context("supply matching playback.runs rows")?;
    ensure!((1..=64).contains(&runs.len()), "expected 1–64 runs");
    let mut keys = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut mismatches = 0;
    let mut stalls = 0;
    let mut incidents = 0;
    let mut max_frame = 0.0_f64;
    let mut max_interval = 0.0_f64;
    for r in runs {
        ensure!(
            r["id"] == src.id && r["sha256"] == digest,
            "foreign pattern or pack digest"
        );
        let (group, test, view) = (key(r, "group")?, key(r, "test")?, key(r, "view")?);
        let trial = r["trial"].as_u64().context("missing trial")?;
        ensure!(
            keys.insert((group, test, view, trial)),
            "duplicate playback row"
        );
        let received = r["packets"].as_u64().context("missing packets")?;
        let pauses = r["stalls"].as_array().context("missing stalls")?.len();
        let frames = r["clientIncidents"]
            .as_array()
            .context("missing clientIncidents")?
            .len();
        let frame = r["maxFrame"].as_f64().context("missing maxFrame")?;
        let interval = r["intervalMs"].as_f64().context("missing intervalMs")?;
        ensure!(interval >= 0. && frame >= 0., "negative timings");
        max_frame = max_frame.max(frame);
        max_interval = max_interval.max(interval);
        stalls += pauses;
        incidents += frames;
        mismatches += usize::from(received != expected);
        if pauses + frames > 0 || received != expected {
            warnings.push(json!({"group":r["group"],"test":r["test"],"view":r["view"],"trial":trial,
                "packets":received,"stalls":pauses,"client_incidents":frames,"max_frame_ms":frame,"max_interval_ms":interval}));
        }
    }
    Ok(
        json!({"id":src.id,"input_sha256":src.stamp.resolved,"pack_sha256":digest,"runs":runs.len(),
        "evidence":"supplied_receipts","archive_verified":false,
        "run_keys":keys,"needs_attention":!warnings.is_empty(),
        "expected_near_packets":expected,"packet_differences":mismatches,
        "stalls":stalls,"client_incidents":incidents,"max_frame_ms":max_frame,
        "max_interval_ms":max_interval,"warnings":warnings,
        "note":"Matched supplied manifest, plan and run fields only. Review original timings and captures. Distance culling can also change packet counts."}),
    )
}
