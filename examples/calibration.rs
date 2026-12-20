//! Two matched 5 x 4 calibration grids, each cell one isolated birth cohort.
use anyhow::Result;
use mcfx::particle::Kind;
use serde_json::json;
fn main() -> Result<()> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("dist/temper");
    std::fs::create_dir_all(&folder)?;
    for (id, moving) in [("txbench", false), ("txdrift", true)] {
        let mut emitters = vec![];
        for (i, &k) in Kind::ALL.iter().enumerate() {
            let n = if matches!(k, Kind::Flash | Kind::Sweep) {
                1
            } else {
                128
            };
            let mut output = json!({"particle":k.id(),"count":{"const":if moving {0}else{n}}});
            if !k.config().is_null() {
                output["config"] = k.config();
            }
            if moving {
                output["delta"] = json!({"const":[0.10,0.05,0.0]});
                output["speed"] = json!({"const":1.0});
            }
            let points: Vec<_> = (0..if moving { n } else { 1 })
                .map(|_| json!({"position":[(i%5) as f64*2.3-4.6,1.0,(i/5) as f64*2.3-3.45]}))
                .collect();
            emitters.push(json!({"id":format!("p{i}"),"output":output,
                "source":{"type":"points","points":points},"schedule":{"type":"once","at_tick":4}}));
        }
        let doc = json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":id,
            "label":"粒子校准场","seed":125,"timeline":{"duration_ticks":12,"loop":false},"emitters":emitters});
        std::fs::write(
            folder.join(format!("{id}.mcfx.json")),
            serde_json::to_vec(&doc)?,
        )?;
    }
    Ok(())
}
