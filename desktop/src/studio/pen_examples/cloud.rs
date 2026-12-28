//! Guided sketches. Build the editable strokes in the document, not by loading a finished example.
use super::*;

const AZURE: V = [0.08, 0.33, 0.74];
const FROST: V = [0.35, 0.88, 1.];
const CREAM: V = [1., 0.91, 0.55];

// Six brush passes share two alternating refresh windows. The cusp of each volute
// coils back on itself, while the tails are kept far apart in depth.
fn cloud_line(
    id: &str,
    label: &str,
    points: &[V],
    quota: u32,
    times: [u32; 3],
    colors: [V; 3],
) -> Value {
    let mut l = line(id, label, points, quota, times, colors);
    let s = &mut l["source"]["settings"];
    s["temporal"] =
        json!({"mode":"smart","phases":4,"continuity":0.94,"persistence":0.72,"compensation":0.9});
    s["write"]["glow"] = json!(0.87);
    s["style"]["width"] = json!([[0, 0], [0.25, 0.08], [0.72, 0.033], [1, 0]]);
    s["style"]["grain"] = json!([
        [0, 0.35],
        [0.22, 0.92],
        [0.63, 1.12],
        [0.91, 0.77],
        [1, 0.45]
    ]);
    s["style"]["scatter"] = json!(0.004);
    s["style"]["twist"] = json!(45);
    s["wind"] = json!({"vector":[0.14,0.055,0.14],"phase":times[0] as f64/128.0,"period":146});
    l
}

fn cirrus(single: bool) -> Value {
    let mut l = cloud_line(
        "silk_sky",
        "流云长线",
        &[
            [-4.70, 1.70, 0.91],
            [-3.45, 1.89, 0.82],
            [-2.27, 2.53, 0.52],
            [-1.30, 2.96, 0.18],
            [0.42, 2.88, -0.17],
            [2.06, 2.65, -0.55],
            [3.19, 2.84, -0.66],
            [3.69, 3.56, -0.45],
            [3.49, 4.15, -0.19],
            [2.91, 4.41, 0.11],
            [2.32, 4.27, 0.34],
            [2.12, 3.76, 0.57],
            [2.48, 3.47, 0.60],
            [2.88, 3.57, 0.54],
            [2.92, 3.87, 0.44],
            [2.71, 3.91, 0.38],
        ],
        if single { 20 } else { 30 },
        [4, 103, 274],
        [AZURE, FROST, CREAM],
    );
    l["source"]["settings"]["protect"] = json!([0.36, 0.73, 0.91]);
    if single {
        l["source"]["settings"]["wind"] = json!({"vector":[0.35,0.32,0.47],"period":105});
    }
    l
}

fn cloud(name: &str, doc: &mut Value) -> (Vec<Value>, u32) {
    match name {
        "一缕起势" | "行云起势" => {
            doc["timeline"]["duration_ticks"] = json!(320);
            (vec![cirrus(name == "一缕起势")], 112)
        }
        "卷云头" => {
            let crown = cloud_line(
                "cloud_head",
                "云头",
                &[
                    [-2.12, 3.00, 0.16],
                    [-1.66, 3.51, -0.11],
                    [-1.36, 4.33, -0.36],
                    [-0.91, 5.15, -0.53],
                    [-0.15, 5.57, -0.65],
                    [0.74, 5.55, -0.52],
                    [1.45, 5.07, -0.35],
                    [1.63, 4.38, -0.17],
                    [1.35, 3.80, 0.10],
                    [0.68, 3.52, 0.38],
                    [-0.01, 3.68, 0.49],
                    [-0.36, 4.18, 0.42],
                    [-0.17, 4.70, 0.32],
                    [0.33, 4.94, 0.21],
                    [0.82, 4.70, 0.16],
                    [0.86, 4.29, 0.22],
                    [0.55, 4.10, 0.30],
                    [0.30, 4.28, 0.42],
                    [0.39, 4.48, 0.46],
                ],
                29,
                [41, 89, 262],
                [AZURE, PEARL, CREAM],
            );
            let wisp = cloud_line(
                "west",
                "回岚",
                &[
                    [-4.69, 2.32, 0.03],
                    [-4.05, 2.44, -0.11],
                    [-3.49, 2.88, -0.49],
                    [-3.39, 3.54, -0.81],
                    [-3.07, 3.98, -0.97],
                    [-2.53, 4.17, -0.89],
                    [-2.06, 3.91, -0.72],
                    [-2.09, 3.45, -0.31],
                    [-2.45, 3.26, 0.13],
                    [-2.78, 3.38, 0.34],
                    [-2.66, 3.69, 0.42],
                    [-2.42, 3.66, 0.33],
                ],
                16,
                [72, 66, 251],
                [AZURE, FROST, LIGHT],
            );
            (vec![crown, wisp], 141)
        }
        "舒云尾" => {
            let tail = cloud_line(
                "cloud_bank",
                "层云",
                &[
                    [-4.02, 1.04, -0.71],
                    [-2.96, 1.14, -0.56],
                    [-1.21, 2.11, -0.22],
                    [-0.5, 2.21, 0.18],
                    [1.51, 1.96, 0.43],
                    [2.72, 2.10, 0.82],
                    [3.95, 2.55, 0.88],
                    [4.67, 3.23, 0.70],
                ],
                19,
                [103, 62, 266],
                [[0.06, 0.28, 0.59], JADE, FROST],
            );
            let curl = cloud_line(
                "drift",
                "轻烟",
                &[
                    [-1.44, 1.03, 0.39],
                    [-0.92, 1.48, 0.49],
                    [0.09, 1.60, 0.72],
                    [1.05, 1.35, 1.09],
                    [1.93, 1.11, 1.20],
                    [3.01, 1.21, 1.33],
                ],
                12,
                [128, 49, 244],
                [AZURE, FROST, PEARL],
            );
            (vec![tail, curl], 170)
        }
        "描金" => {
            let mut light = cloud_line(
                "thread_gold",
                "一线金",
                &[
                    [-3.24, 1.65, 1.17],
                    [-2.36, 2.00, 0.80],
                    [-1.07, 2.57, 0.41],
                    [0.01, 2.61, 0.06],
                    [1.16, 2.41, -0.20],
                    [2.01, 2.30, -0.20],
                ],
                12,
                [155, 46, 260],
                [GOLD, CREAM, GOLD],
            );
            light["source"]["settings"]["style"]["grain"] =
                json!([[0, 0.4], [0.55, 0.78], [1, 0.31]]);
            (vec![light], 211)
        }
        _ => unreachable!(),
    }
}

pub(super) fn apply(name: &str, doc: &mut Value) -> Option<(u32, usize)> {
    let (mode, tick, index) = match name {
        "行云起势" | "一缕起势" | "卷云头" | "舒云尾" | "描金" => {
            let (add, t) = cloud(name, doc);
            let layers = doc["emitters"].as_array_mut()?;
            if name.ends_with("起势") {
                layers.clear();
            }
            let i = layers.len();
            layers.extend(add);
            return Some((t, i));
        }
        "连点成线" => ("interleave", 102, 0),
        "疏密有间" => ("progressive", 102, 0),
        "动中留锋" => ("smart", 102, 0),
        "幽兰连笔" => ("interleave", 206, 1),
        "幽兰凝墨" => ("smart", 206, 1),
        "鱼尾交错" => ("interleave", 152, 4),
        "运动补偿" => ("smart", 152, 4),
        _ => return None,
    };
    for layer in doc["emitters"].as_array_mut()? {
        if layer["source"]["kind"] != "ink_stroke" {
            continue;
        }
        let s = &mut layer["source"]["settings"];
        s["temporal"] = json!({"mode":mode,"phases":4,"continuity":0.96,"persistence":0.72,"compensation":0.98});
        if name == "疏密有间" {
            s["temporal"]["gaps"] = json!([[0.3, 0.42], [0.69, 0.77]]);
        } else if name == "动中留锋" {
            s["wind"] = json!({"vector":[0.16,0.87,0.56],"period":37,"phase":0.04});
        }
    }
    Some((tick, index))
}
