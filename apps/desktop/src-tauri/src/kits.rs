//! Ready-made 3D models ("kits") for the 3D view: a server rack, a laptop, a database, a person…
//! The model asks for one by name (`{"name": "web", "kit": "server"}`) and it's built here from
//! the plain shapes the window already draws, as one object with named parts ("web fans",
//! "web power supply"). So marks (`[[3d web fans]]`), Explode and Cut reach inside it, it looks
//! like everything else Pixie draws, and it costs no files: each kit is a few lines below.
//!
//! Kit space: y is up, the front faces +z, and a kit stands on its base point. The first part is
//! the body; it sits above the base point, and every other part's `at` is relative to the centre
//! of the part it belongs to (the body unless `on` says otherwise). Copies are offsets in the
//! frame of the part's parent, turned here into the part's own frame when the part is rotated.

use serde_json::{json, Map, Value};

#[derive(Clone)]
pub struct Part {
    id: String,
    obj: Map<String, Value>,
    parent: String,
    /// Takes the colour the model asks for (the body, mostly).
    tint: bool,
}

fn p(id: impl Into<String>, shape: &str, at: [f64; 3], size: [f64; 3], color: &str) -> Part {
    let mut obj = Map::new();
    obj.insert("shape".into(), json!(shape));
    obj.insert("at".into(), json!(at));
    obj.insert("size".into(), json!(size));
    obj.insert("color".into(), json!(color));
    Part { id: id.into(), obj, parent: String::new(), tint: false }
}

impl Part {
    /// The part's label: hidden until the part is lit or the model is pulled apart.
    fn label(mut self, l: &str) -> Self {
        self.obj.insert("label".into(), json!(l));
        self
    }
    fn on(mut self, parent: &str) -> Self {
        self.parent = parent.into();
        self
    }
    fn mat(mut self, m: &str) -> Self {
        self.obj.insert("material".into(), json!(m));
        self
    }
    fn rot(mut self, r: [f64; 3]) -> Self {
        self.obj.insert("rotate".into(), json!(r));
        self
    }
    fn copies(mut self, c: Vec<[f64; 3]>) -> Self {
        self.obj.insert("copies".into(), json!(c));
        self
    }
    fn alpha(mut self, o: f64) -> Self {
        self.obj.insert("opacity".into(), json!(o));
        self
    }
    fn tint(mut self) -> Self {
        self.tint = true;
        self
    }
    fn spin(mut self, deg: f64, axis: &str) -> Self {
        self.obj.insert("motion".into(), json!({ "spin": deg, "axis": axis }));
        self
    }
    fn pulse(mut self, amount: f64, period: f64) -> Self {
        self.obj.insert("motion".into(), json!({ "pulse": { "amount": amount, "period": period } }));
        self
    }
    fn bob(mut self, height: f64, period: f64) -> Self {
        self.obj.insert("motion".into(), json!({ "bob": { "height": height, "period": period } }));
        self
    }
    fn set(mut self, k: &str, v: Value) -> Self {
        self.obj.insert(k.into(), v);
        self
    }
}

pub struct Kit {
    pub id: &'static str,
    pub title: &'static str,
    /// What `count` means for this kit, its default and its range; None when it has none.
    pub count: Option<(&'static str, u32, u32, u32)>,
    build: fn(u32) -> Vec<Part>,
}

/// `n` copies along `step` (the first one is the part itself, so n - 1 offsets).
fn row(n: u32, step: [f64; 3]) -> Vec<[f64; 3]> {
    (1..n).map(|i| [step[0] * i as f64, step[1] * i as f64, step[2] * i as f64]).collect()
}

/// An `a` × `b` grid of copies along two steps, less the part itself.
fn grid(a: u32, s1: [f64; 3], b: u32, s2: [f64; 3]) -> Vec<[f64; 3]> {
    let mut out = vec![];
    for j in 0..b {
        for i in 0..a {
            if i + j > 0 {
                let (i, j) = (i as f64, j as f64);
                out.push([s1[0] * i + s2[0] * j, s1[1] * i + s2[1] * j, s1[2] * i + s2[2] * j]);
            }
        }
    }
    out
}

const CHASSIS: &str = "#3a3d42";
const DARK: &str = "#24262a";
const STEEL: &str = "#c9ccd1";
const BOARD: &str = "#2f7d4a";
const GOLD: &str = "#d4a843";
const SCREEN: &str = "#3b6fd1";
const LED: &str = "#4fdf7a";

// Servers and networks.

fn server(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.2, 0.0], [1.8, 0.4, 1.2], CHASSIS).tint(),
        p("front", "box", [0.0, 0.0, 0.61], [1.8, 0.38, 0.03], DARK).label("Front panel"),
        p("drives", "box", [-0.62, 0.08, 0.64], [0.3, 0.1, 0.03], "#6b7078").label("Drives").copies(grid(3, [0.35, 0.0, 0.0], 2, [0.0, -0.15, 0.0])),
        p("lights", "sphere", [0.75, 0.08, 0.64], [0.06, 0.06, 0.06], LED).mat("glow").label("Status lights").copies(vec![[0.0, -0.15, 0.0]]).pulse(0.3, 1.4),
        p("processor", "box", [-0.2, -0.1, -0.1], [0.35, 0.06, 0.35], STEEL).mat("metal").label("Processor"),
        p("memory", "box", [0.15, -0.08, -0.1], [0.04, 0.18, 0.5], BOARD).label("Memory").copies(row(4, [0.08, 0.0, 0.0])),
        p("fans", "cylinder", [-0.6, -0.02, 0.35], [0.2, 0.05, 0.2], "#1e1f22").rot([90.0, 0.0, 0.0]).label("Fans").copies(row(3, [0.4, 0.0, 0.0])),
        p("power supply", "box", [0.6, -0.02, -0.3], [0.4, 0.3, 0.5], "#55595f").label("Power supply"),
    ]
}

fn server_rack(n: u32) -> Vec<Part> {
    let sp = (2.3 / n as f64).min(0.34);
    let mut parts = vec![
        p("", "box", [0.0, 1.3, 0.0], [1.3, 2.6, 1.1], "#1b1c1f").alpha(0.2).mat("glass").tint(),
        p("frame", "box", [-0.6, 0.0, 0.5], [0.07, 2.6, 0.07], "#2a2c30").label("Frame").copies(vec![[1.2, 0.0, 0.0], [0.0, 0.0, -1.0], [1.2, 0.0, -1.0]]),
        p("top", "box", [0.0, 1.26, 0.0], [1.3, 0.08, 1.1], "#2a2c30").copies(vec![[0.0, -2.52, 0.0]]),
    ];
    for i in 1..=n {
        let y = -1.15 + sp * (i as f64 - 0.5);
        parts.push(p(format!("server {i}"), "box", [0.0, y, 0.0], [1.1, sp * 0.8, 0.95], "#4a4f57").label(&format!("Server {i}")));
    }
    parts.push(p("lights", "sphere", [0.42, -1.15 + sp * 0.5, 0.49], [0.05, 0.05, 0.05], LED).mat("glow").label("Status lights").copies(row(n, [0.0, sp, 0.0])).pulse(0.35, 1.2));
    parts
}

fn router(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.125, 0.0], [1.3, 0.25, 0.85], DARK).tint(),
        p("antennas", "cylinder", [-0.5, 0.5, -0.35], [0.05, 0.8, 0.05], "#1b1c1f").label("Antennas").copies(row(3, [0.5, 0.0, 0.0])),
        p("lights", "sphere", [-0.45, 0.04, 0.43], [0.05, 0.05, 0.05], LED).mat("glow").label("Lights").copies(row(5, [0.15, 0.0, 0.0])).pulse(0.3, 0.9),
        p("ports", "box", [-0.3, 0.0, -0.43], [0.12, 0.08, 0.03], "#0d0d0d").label("Ports").copies(row(4, [0.18, 0.0, 0.0])),
    ]
}

fn switch(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.1, 0.0], [2.0, 0.2, 1.0], CHASSIS).tint(),
        p("ports", "box", [-0.75, -0.02, 0.5], [0.12, 0.08, 0.03], "#0d0d0d").label("Ports").copies(row(10, [0.165, 0.0, 0.0])),
        p("lights", "sphere", [-0.75, 0.06, 0.51], [0.04, 0.04, 0.04], LED).mat("glow").label("Link lights").copies(row(10, [0.165, 0.0, 0.0])).pulse(0.3, 0.7),
        p("uplink", "box", [0.88, -0.02, 0.5], [0.12, 0.08, 0.03], "#1f4fa0").label("Uplink"),
    ]
}

fn firewall(_: u32) -> Vec<Part> {
    let mut bricks = vec![];
    for r in 0..5 {
        let xs: &[f64] = if r % 2 == 0 { &[0.0, 0.5, 1.0, 1.5] } else { &[0.25, 0.75, 1.25] };
        for &x in xs {
            bricks.push([x, r as f64 * 0.24, 0.0]);
        }
    }
    bricks.remove(0);
    vec![
        p("", "box", [0.0, 0.6, 0.0], [2.0, 1.2, 0.42], "#7a3426").tint(),
        p("bricks", "box", [-0.75, -0.48, 0.0], [0.46, 0.2, 0.46], "#c0533a").label("Rules").copies(bricks),
        p("shield", "dome", [0.0, 0.62, 0.0], [0.6, 0.6, 0.6], GOLD).mat("metal").label("Shield"),
    ]
}

fn load_balancer(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.17, 0.0], [1.8, 0.34, 1.0], CHASSIS).tint(),
        p("lights", "sphere", [-0.7, 0.06, 0.51], [0.05, 0.05, 0.05], LED).mat("glow").label("Lights").copies(row(3, [0.15, 0.0, 0.0])).pulse(0.3, 1.0),
        p("ports", "box", [0.2, -0.05, 0.5], [0.14, 0.1, 0.03], "#0d0d0d").label("Ports").copies(row(4, [0.2, 0.0, 0.0])),
        p("splitter", "pyramid", [0.0, 0.32, 0.0], [0.5, 0.3, 0.5], "#4f8df5").label("Splits the traffic"),
    ]
}

fn database(n: u32) -> Vec<Part> {
    // A band between each layer (none with one layer).
    let h = 0.45 * n as f64;
    let mut parts = vec![
        p("", "cylinder", [0.0, h / 2.0, 0.0], [1.2, h, 1.2], "#3f6fd8").tint(),
        p("top", "cylinder", [0.0, h / 2.0 + 0.01, 0.0], [1.18, 0.03, 1.18], "#7fa3ee").label("Data"),
    ];
    if n > 1 {
        parts.push(p("bands", "cylinder", [0.0, -h / 2.0 + 0.45, 0.0], [1.24, 0.05, 1.24], "#e8eef9").label("Layers").copies(row(n - 1, [0.0, 0.45, 0.0])));
    }
    parts
}

fn cloud(_: u32) -> Vec<Part> {
    vec![
        p("", "sphere", [0.0, 0.85, 0.0], [1.3, 1.3, 1.3], "#f2f2f2").tint(),
        p("puffs", "sphere", [-0.8, -0.2, 0.0], [0.95, 0.95, 0.95], "#f2f2f2").copies(vec![[1.6, 0.0, 0.0]]),
        p("small puffs", "sphere", [-0.4, 0.25, 0.35], [0.7, 0.7, 0.7], "#f2f2f2").copies(vec![[0.85, -0.05, -0.1], [-0.75, -0.55, -0.2], [1.6, -0.55, -0.4]]),
    ]
}

fn access_point(_: u32) -> Vec<Part> {
    vec![
        p("", "dome", [0.0, 0.0, 0.0], [0.7, 0.7, 0.7], "#f2f2f2").tint(),
        p("light", "sphere", [0.0, 0.36, 0.0], [0.08, 0.08, 0.08], LED).mat("glow").label("Light"),
        p("signal", "ring", [0.0, 0.25, 0.0], [1.3, 1.3, 1.3], "#3fbfb4").mat("glow").label("Wi-Fi signal").pulse(0.12, 1.6),
        p("wider signal", "ring", [0.0, 0.25, 0.0], [2.2, 2.2, 2.2], "#3fbfb4").mat("glow").alpha(0.6).pulse(0.08, 1.6),
    ]
}

fn cell_tower(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 2.0, 0.0], [0.16, 4.0, 0.16], "#9a9a9a").mat("metal").tint(),
        p("legs", "pyramid", [0.0, -1.2, 0.0], [1.2, 1.6, 1.2], "#7a7d82").alpha(0.35).label("Legs"),
        p("antennas", "box", [0.0, 1.4, 0.2], [0.14, 0.7, 0.06], "#f2f2f2").label("Antennas").copies(vec![[0.2, 0.0, -0.2], [-0.2, 0.0, -0.2], [0.0, 0.0, -0.4]]),
        p("light", "sphere", [0.0, 2.05, 0.0], [0.12, 0.12, 0.12], "#ff4a3d").mat("glow").label("Warning light").pulse(0.3, 1.5),
        p("signal", "ring", [0.0, 1.4, 0.0], [1.8, 1.8, 1.8], "#3fbfb4").mat("glow").alpha(0.7).label("Signal").pulse(0.1, 1.8),
    ]
}

fn satellite(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.6, 0.0], [0.8, 0.8, 0.8], GOLD).mat("metal").tint(),
        p("solar panels", "box", [-1.3, 0.0, 0.0], [1.6, 0.04, 0.7], "#2a4fa8").mat("metal").label("Solar panels").copies(vec![[2.6, 0.0, 0.0]]),
        p("arms", "cylinder", [-0.45, 0.0, 0.0], [0.05, 0.2, 0.05], STEEL).rot([0.0, 0.0, 90.0]).copies(vec![[0.9, 0.0, 0.0]]),
        p("dish", "dome", [0.0, 0.0, 0.62], [0.7, 0.7, 0.7], "#e8e8e8").rot([-90.0, 0.0, 0.0]).label("Dish"),
        p("antenna", "cylinder", [0.0, 0.0, 0.75], [0.04, 0.3, 0.04], STEEL).rot([90.0, 0.0, 0.0]).label("Antenna"),
    ]
}

fn person(_: u32) -> Vec<Part> {
    vec![
        p("", "capsule", [0.0, 1.05, 0.0], [0.55, 0.9, 0.55], "#5b8def").tint(),
        p("head", "sphere", [0.0, 0.73, 0.0], [0.42, 0.42, 0.42], "#f2f2f2").label("Head"),
        p("arms", "capsule", [-0.4, 0.0, 0.0], [0.17, 0.78, 0.17], "#5b8def").label("Arms").copies(vec![[0.8, 0.0, 0.0]]),
        p("legs", "capsule", [-0.14, -0.73, 0.0], [0.21, 0.72, 0.21], "#3a3d42").label("Legs").copies(vec![[0.28, 0.0, 0.0]]),
    ]
}

// Computers.

fn desktop(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.9, 0.0], [0.9, 1.8, 1.7], CHASSIS).alpha(0.3).mat("glass").tint(),
        p("motherboard", "box", [-0.4, 0.05, -0.05], [0.04, 1.5, 1.4], BOARD).label("Motherboard"),
        p("processor", "box", [-0.33, 0.35, 0.15], [0.08, 0.26, 0.26], STEEL).mat("metal").label("Processor"),
        p("cooler", "cylinder", [-0.22, 0.35, 0.15], [0.36, 0.14, 0.36], "#9a9a9a").rot([0.0, 0.0, 90.0]).mat("metal").label("Cooler"),
        p("memory", "box", [-0.3, 0.35, -0.25], [0.06, 0.5, 0.05], BOARD).label("Memory").copies(row(3, [0.0, 0.0, -0.1])),
        p("graphics card", "box", [-0.12, -0.18, 0.05], [0.5, 0.14, 1.15], "#30333a").label("Graphics card"),
        p("power supply", "box", [0.0, -0.65, -0.45], [0.8, 0.45, 0.7], "#55595f").label("Power supply"),
        p("drive", "box", [0.05, -0.65, 0.45], [0.5, 0.12, 0.6], "#6b7078").label("Drive"),
        p("fans", "gear", [0.0, 0.45, 0.84], [0.42, 0.06, 0.42], "#1e1f22").set("teeth", json!(7)).rot([90.0, 0.0, 0.0]).label("Fans").spin(240.0, "y"),
        p("power button", "sphere", [0.3, 0.78, 0.86], [0.08, 0.08, 0.08], "#4f8df5").mat("glow").label("Power button"),
    ]
}

fn monitor(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 1.25, 0.0], [2.0, 1.2, 0.08], "#1b1c1f").tint(),
        p("screen", "box", [0.0, 0.02, 0.045], [1.86, 1.06, 0.02], SCREEN).mat("glow").label("Screen"),
        p("stand", "box", [0.0, -0.85, -0.08], [0.15, 0.6, 0.08], "#9aa0a8").mat("metal").label("Stand"),
        p("base", "box", [0.0, -1.225, -0.05], [0.7, 0.05, 0.45], "#9aa0a8").mat("metal"),
    ]
}

fn laptop(_: u32) -> Vec<Part> {
    // The lid stands on the hinge along the back edge, tipped back 15 degrees.
    let (a, h) = (15f64.to_radians(), 1.0);
    vec![
        p("", "box", [0.0, 0.035, 0.0], [1.6, 0.07, 1.1], "#9aa0a8").mat("metal").tint(),
        p("keyboard", "box", [-0.55, 0.045, -0.3], [0.085, 0.02, 0.085], "#2a2a2a").label("Keyboard").copies(grid(12, [0.1, 0.0, 0.0], 4, [0.0, 0.0, 0.1])),
        p("trackpad", "box", [0.0, 0.04, 0.3], [0.5, 0.02, 0.3], "#b8bec6").label("Trackpad"),
        p("lid", "box", [0.0, 0.035 + a.cos() * h / 2.0, -0.55 - a.sin() * h / 2.0], [1.6, h, 0.04], "#9aa0a8").mat("metal").rot([-15.0, 0.0, 0.0]).label("Lid"),
        p("screen", "box", [0.0, 0.02, 0.025], [1.45, 0.85, 0.02], SCREEN).mat("glow").on("lid").label("Screen"),
    ]
}

fn phone(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.55, 0.0], [0.55, 1.1, 0.07], "#1b1c1f").tint(),
        p("screen", "box", [0.0, 0.0, 0.04], [0.5, 1.02, 0.02], SCREEN).mat("glow").label("Screen"),
        p("camera", "cylinder", [-0.15, 0.42, -0.045], [0.1, 0.02, 0.1], "#0d0d0d").rot([90.0, 0.0, 0.0]).label("Camera"),
    ]
}

fn tablet(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.75, 0.0], [1.1, 1.5, 0.06], "#9aa0a8").mat("metal").tint(),
        p("screen", "box", [0.0, 0.0, 0.035], [1.0, 1.4, 0.02], SCREEN).mat("glow").label("Screen"),
        p("camera", "cylinder", [0.0, 0.66, 0.04], [0.04, 0.02, 0.04], "#0d0d0d").rot([90.0, 0.0, 0.0]).label("Camera"),
    ]
}

fn keyboard(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.035, 0.0], [1.9, 0.07, 0.65], "#9aa0a8").tint(),
        p("keys", "box", [-0.78, 0.055, -0.2], [0.11, 0.04, 0.11], "#2a2a2a").label("Keys").copies(grid(13, [0.13, 0.0, 0.0], 3, [0.0, 0.0, 0.13])),
        p("space bar", "box", [0.0, 0.055, 0.2], [0.75, 0.04, 0.11], "#2a2a2a").label("Space bar"),
    ]
}

// Inside a computer.

fn cpu(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.11, 0.0], [1.2, 0.1, 1.2], BOARD).tint(),
        p("heat spreader", "box", [0.0, 0.09, 0.0], [0.9, 0.08, 0.9], STEEL).mat("metal").label("Heat spreader"),
        p("die", "box", [0.0, 0.065, 0.0], [0.42, 0.03, 0.42], "#333333").label("Die (the chip itself)"),
        p("pins", "box", [-0.49, -0.08, -0.49], [0.04, 0.06, 0.04], GOLD).mat("metal").label("Pins").copies(grid(8, [0.14, 0.0, 0.0], 8, [0.0, 0.0, 0.14])),
    ]
}

fn memory(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.4, 0.0], [2.6, 0.7, 0.05], BOARD).tint(),
        p("chips", "box", [-1.0, 0.04, 0.045], [0.32, 0.36, 0.04], "#1b1c1f").label("Memory chips").copies(row(6, [0.4, 0.0, 0.0])),
        p("contacts", "box", [-1.2, -0.3, 0.0], [0.05, 0.1, 0.06], GOLD).mat("metal").label("Contacts").copies(row(22, [0.115, 0.0, 0.0])),
    ]
}

fn ssd(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.03, 0.0], [2.2, 0.06, 0.8], BOARD).tint(),
        p("flash chips", "box", [-0.15, 0.045, 0.0], [0.45, 0.03, 0.6], "#1b1c1f").label("Flash memory").copies(row(3, [0.55, 0.0, 0.0])),
        p("controller", "box", [-0.72, 0.045, 0.0], [0.35, 0.03, 0.35], "#30333a").label("Controller"),
        p("connector", "box", [-1.05, 0.0, -0.3], [0.04, 0.065, 0.05], GOLD).mat("metal").label("Connector").copies(row(10, [0.0, 0.0, 0.065])),
    ]
}

fn hard_drive(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.125, 0.0], [1.5, 0.25, 2.0], "#7b8088").mat("metal").alpha(0.55).tint(),
        p("platter", "disc", [0.0, 0.03, -0.25], [1.3, 1.3, 1.3], "#d8dbe0").mat("metal").label("Platter (the disk)").spin(360.0, "y"),
        p("spindle", "cylinder", [0.0, 0.06, -0.25], [0.18, 0.12, 0.18], STEEL).mat("metal").label("Spindle motor"),
        p("arm", "box", [0.45, 0.08, 0.3], [0.08, 0.04, 0.95], "#4a4f57").rot([0.0, 25.0, 0.0]).label("Read/write arm"),
        p("circuit board", "box", [0.0, -0.13, 0.0], [1.4, 0.02, 1.9], BOARD).label("Circuit board"),
    ]
}

fn gpu(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.3, 0.0], [2.6, 0.35, 1.1], "#30333a").tint(),
        p("fan 1", "gear", [-0.6, 0.18, 0.0], [0.8, 0.04, 0.8], "#1e1f22").set("teeth", json!(9)).label("Fan").spin(300.0, "y"),
        p("fan 2", "gear", [0.6, 0.18, 0.0], [0.8, 0.04, 0.8], "#1e1f22").set("teeth", json!(9)).label("Fan").spin(-300.0, "y"),
        p("board", "box", [0.0, -0.21, 0.0], [2.6, 0.05, 1.1], BOARD).label("Board"),
        p("chip", "box", [0.0, -0.15, 0.0], [0.5, 0.06, 0.5], STEEL).mat("metal").label("Graphics chip"),
        p("video memory", "box", [-0.5, -0.17, -0.35], [0.2, 0.03, 0.2], "#1b1c1f").label("Video memory").copies(vec![[1.0, 0.0, 0.0], [0.0, 0.0, 0.7], [1.0, 0.0, 0.7]]),
        p("bracket", "box", [-1.32, 0.0, 0.0], [0.04, 0.6, 1.1], STEEL).mat("metal").label("Bracket and ports"),
        p("connector", "box", [-0.6, -0.27, 0.55], [0.06, 0.08, 0.04], GOLD).mat("metal").label("PCIe connector").copies(row(16, [0.08, 0.0, 0.0])),
    ]
}

fn motherboard(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.03, 0.0], [3.0, 0.06, 2.4], "#2a5a3a").tint(),
        p("socket", "box", [-0.4, 0.07, -0.35], [0.6, 0.08, 0.6], STEEL).mat("metal").label("Processor socket"),
        p("memory slots", "box", [0.3, 0.08, -0.4], [0.06, 0.1, 1.3], "#1b1c1f").label("Memory slots").copies(row(4, [0.14, 0.0, 0.0])),
        p("expansion slots", "box", [-0.3, 0.07, 0.45], [1.6, 0.08, 0.08], "#1b1c1f").label("Expansion slots").copies(row(3, [0.0, 0.0, 0.25])),
        p("chipset", "box", [0.9, 0.06, 0.7], [0.4, 0.06, 0.4], STEEL).mat("metal").label("Chipset"),
        p("ports", "box", [-1.35, 0.2, -0.4], [0.3, 0.35, 1.0], "#6b7078").label("Ports"),
        p("battery", "disc", [0.9, 0.06, 0.2], [0.3, 0.3, 0.3], STEEL).mat("metal").label("Clock battery"),
    ]
}

fn fan(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.5, 0.0], [1.0, 1.0, 0.25], "#2a2c30").alpha(0.3).mat("glass").tint(),
        p("blades", "gear", [0.0, 0.0, 0.0], [0.9, 0.08, 0.9], "#1e1f22").set("teeth", json!(7)).rot([90.0, 0.0, 0.0]).label("Blades").spin(400.0, "y"),
        p("hub", "cylinder", [0.0, 0.0, 0.02], [0.3, 0.12, 0.3], CHASSIS).rot([90.0, 0.0, 0.0]).label("Motor"),
    ]
}

fn power_supply(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.425, 0.0], [1.5, 0.85, 1.4], "#55595f").tint(),
        p("fan", "gear", [0.0, 0.43, 0.0], [0.9, 0.04, 0.9], "#1e1f22").set("teeth", json!(7)).label("Fan").spin(300.0, "y"),
        p("socket", "box", [0.45, 0.1, -0.71], [0.3, 0.2, 0.03], "#0d0d0d").label("Mains socket"),
        p("switch", "box", [0.1, 0.1, -0.71], [0.12, 0.18, 0.03], "#e5554f").label("Switch"),
        p("cables", "tube", [0.0, 0.0, 0.0], [0.06, 0.06, 0.06], "#0d0d0d").set("path", json!([[0.0, -0.1, 0.7], [0.0, -0.25, 1.0], [0.3, -0.4, 1.3]])).label("Cables").copies(vec![[0.2, 0.0, 0.0], [-0.2, 0.0, 0.0]]),
    ]
}

fn battery(_: u32) -> Vec<Part> {
    vec![
        p("", "cylinder", [0.0, 0.7, 0.0], [0.6, 1.4, 0.6], "#3a8f5a").tint(),
        p("positive end", "cylinder", [0.0, 0.75, 0.0], [0.22, 0.1, 0.22], STEEL).mat("metal").label("+ end"),
        p("negative end", "cylinder", [0.0, -0.71, 0.0], [0.55, 0.02, 0.55], STEEL).mat("metal").label("- end"),
        p("band", "cylinder", [0.0, 0.45, 0.0], [0.62, 0.35, 0.62], "#1b1c1f").label("Label"),
    ]
}

// Places and data.

fn office(n: u32) -> Vec<Part> {
    let h = 0.5 * n as f64;
    vec![
        p("", "box", [0.0, h / 2.0, 0.0], [1.6, h, 1.4], "#5b6f8f").tint(),
        p("windows", "box", [-0.54, -h / 2.0 + 0.3, 0.71], [0.26, 0.26, 0.02], "#a9c8f0").mat("glow").label("Floors").copies(grid(4, [0.36, 0.0, 0.0], n, [0.0, 0.5, 0.0])),
        p("door", "box", [0.0, -h / 2.0 + 0.2, 0.72], [0.4, 0.4, 0.02], "#2a2c30").label("Entrance"),
        p("roof", "box", [0.0, h / 2.0 + 0.04, 0.0], [1.7, 0.08, 1.5], "#3a3d42").label("Roof"),
    ]
}

fn house(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.5, 0.0], [1.6, 1.0, 1.4], "#e8dcc8").tint(),
        p("roof", "pyramid", [0.0, 0.85, 0.0], [1.95, 0.7, 1.95], "#b5483a").label("Roof"),
        p("door", "box", [0.0, -0.22, 0.71], [0.3, 0.55, 0.03], "#7a5230").label("Door"),
        p("windows", "box", [-0.5, 0.1, 0.71], [0.3, 0.3, 0.02], "#a9c8f0").label("Windows").copies(vec![[1.0, 0.0, 0.0]]),
        p("chimney", "box", [0.45, 0.95, -0.25], [0.2, 0.5, 0.2], "#8a8f96").label("Chimney"),
    ]
}

fn factory(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.55, 0.0], [2.4, 1.1, 1.4], "#8a8f96").tint(),
        p("chimneys", "cylinder", [0.6, 0.95, -0.3], [0.25, 0.9, 0.25], "#6b7078").label("Chimneys").copies(vec![[0.5, 0.0, 0.0]]),
        p("smoke", "sphere", [0.6, 1.6, -0.3], [0.35, 0.35, 0.35], "#cfcfcf").alpha(0.55).label("Smoke").copies(vec![[0.5, 0.1, 0.0], [0.15, 0.35, 0.05]]).bob(0.12, 3.0),
        p("windows", "box", [-0.9, 0.1, 0.71], [0.3, 0.3, 0.02], "#f2d04b").mat("glow").copies(row(4, [0.45, 0.0, 0.0])),
        p("loading door", "box", [0.85, -0.3, 0.71], [0.5, 0.5, 0.02], "#3a3d42").label("Loading door"),
    ]
}

fn document(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.53, 0.0], [0.8, 1.05, 0.04], "#f2f2f2").tint(),
        p("lines", "box", [0.0, 0.3, 0.025], [0.55, 0.03, 0.02], "#9a9a9a").label("Text").copies(row(7, [0.0, -0.1, 0.0])),
    ]
}

fn container(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.45, 0.0], [2.0, 0.9, 0.9], "#3f7fd8").tint(),
        p("ridges", "box", [-0.8, 0.0, 0.0], [0.04, 0.86, 0.92], "#2f62ad").copies(row(9, [0.2, 0.0, 0.0])),
        p("doors", "box", [1.01, 0.0, 0.0], [0.02, 0.86, 0.86], "#2f62ad").label("Doors"),
    ]
}

fn lock(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.375, 0.0], [0.9, 0.75, 0.3], GOLD).mat("metal").tint(),
        p("shackle", "torus", [0.0, 0.375, 0.0], [0.6, 0.6, 0.6], STEEL).mat("metal").rot([90.0, 0.0, 0.0]).label("Shackle"),
        p("keyhole", "cylinder", [0.0, -0.05, 0.155], [0.1, 0.02, 0.1], "#0d0d0d").rot([90.0, 0.0, 0.0]).label("Keyhole"),
    ]
}

fn globe(_: u32) -> Vec<Part> {
    vec![
        p("", "sphere", [0.0, 1.0, 0.0], [1.6, 1.6, 1.6], "#2f6fb5").tint().spin(20.0, "y"),
        // Sunk in so only a cap shows: the land sits on the sea, not on stilts.
        p("land", "sphere", [0.315, 0.266, 0.394], [0.5, 0.5, 0.5], "#4fbf7a").label("Land").copies(vec![[-0.78, 0.055, -0.316], [-0.157, -0.688, -0.045], [-0.124, -0.085, -0.899]]),
        p("air", "sphere", [0.0, 0.0, 0.0], [1.8, 1.8, 1.8], "#9fd0ff").mat("glass").alpha(0.18).label("Atmosphere"),
    ]
}

// Machines and things.

fn car(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.5, 0.0], [2.4, 0.5, 1.1], "#e5554f").tint(),
        p("cabin", "box", [-0.1, 0.45, 0.0], [1.3, 0.45, 1.0], "#9fc3e6").alpha(0.6).mat("glass").label("Cabin"),
        p("wheels", "cylinder", [-0.75, -0.25, 0.5], [0.5, 0.22, 0.5], "#1b1c1f").rot([90.0, 0.0, 0.0]).label("Wheels").copies(vec![[1.5, 0.0, 0.0], [0.0, 0.0, -1.0], [1.5, 0.0, -1.0]]),
        p("headlights", "sphere", [1.2, 0.05, 0.35], [0.14, 0.14, 0.14], "#f2d04b").mat("glow").label("Headlights").copies(vec![[0.0, 0.0, -0.7]]),
        p("engine", "box", [0.8, 0.0, 0.0], [0.5, 0.3, 0.6], "#55595f").label("Engine"),
    ]
}

fn tree(_: u32) -> Vec<Part> {
    vec![
        p("", "cylinder", [0.0, 0.5, 0.0], [0.25, 1.0, 0.25], "#9a6b45").tint(),
        p("leaves", "cone", [0.0, 1.0, 0.0], [1.4, 1.5, 1.4], "#4fbf7a").label("Leaves").copies(vec![[0.0, 0.6, 0.0]]),
    ]
}

fn solar_panel(_: u32) -> Vec<Part> {
    vec![
        p("", "cylinder", [0.0, 0.5, 0.0], [0.1, 1.0, 0.1], "#9a9a9a").mat("metal").tint(),
        p("panel", "box", [0.0, 0.55, 0.0], [1.8, 0.05, 1.1], "#24407a").mat("metal").rot([25.0, 0.0, 0.0]).label("Panel"),
        p("cells", "box", [-0.66, 0.03, -0.38], [0.4, 0.02, 0.24], "#3f6fd8").mat("metal").on("panel").label("Solar cells").copies(grid(4, [0.44, 0.0, 0.0], 4, [0.0, 0.0, 0.255])),
    ]
}

fn wind_turbine(_: u32) -> Vec<Part> {
    let mut parts = vec![
        p("", "cylinder", [0.0, 1.5, 0.0], [0.2, 3.0, 0.2], "#f2f2f2").tint(),
        p("nacelle", "box", [0.0, 1.55, 0.05], [0.3, 0.3, 0.7], "#e8e8e8").label("Generator"),
        p("hub", "sphere", [0.0, 1.55, 0.45], [0.26, 0.26, 0.26], "#e8e8e8").label("Hub").spin(90.0, "z"),
    ];
    for (i, deg) in [0.0f64, 120.0, 240.0].into_iter().enumerate() {
        let a = deg.to_radians();
        parts.push(p(format!("blade {}", i + 1), "box", [-a.sin() * 0.7, a.cos() * 0.7, 0.0], [0.12, 1.3, 0.04], "#f2f2f2").rot([0.0, 0.0, deg]).on("hub").label("Blade"));
    }
    parts
}

fn light_bulb(_: u32) -> Vec<Part> {
    let profile = json!([[0.17, 0.0], [0.19, 0.15], [0.3, 0.4], [0.45, 0.7], [0.48, 0.95], [0.4, 1.15], [0.22, 1.28], [0.0, 1.32]]);
    vec![
        p("", "lathe", [0.0, 0.4, 0.0], [1.0, 1.0, 1.0], "#fff3c4").set("profile", profile).mat("glass").alpha(0.4).tint(),
        p("base", "cylinder", [0.0, -0.2, 0.0], [0.36, 0.4, 0.36], STEEL).mat("metal").label("Screw base"),
        p("filament", "tube", [0.0, 0.0, 0.0], [0.03, 0.03, 0.03], "#ffb347").set("path", json!([[-0.12, 0.2, 0.0], [-0.12, 0.6, 0.0], [-0.04, 0.72, 0.0], [0.04, 0.62, 0.0], [0.12, 0.72, 0.0], [0.12, 0.2, 0.0]])).mat("glow").label("Filament"),
    ]
}

fn rocket(_: u32) -> Vec<Part> {
    let mut parts = vec![
        p("", "cylinder", [0.0, 1.9, 0.0], [0.6, 2.2, 0.6], "#f2f2f2").tint(),
        p("nose", "cone", [0.0, 1.45, 0.0], [0.6, 0.7, 0.6], "#e5554f").label("Nose cone"),
        p("window", "cylinder", [0.0, 0.5, 0.3], [0.22, 0.04, 0.22], "#9fc3e6").rot([90.0, 0.0, 0.0]).mat("glass").label("Window"),
        p("engine", "cone", [0.0, -1.25, 0.0], [0.45, 0.35, 0.45], "#6b7078").mat("metal").label("Engine"),
        p("flame", "cone", [0.0, -1.7, 0.0], [0.35, 0.6, 0.35], "#f09a3e").rot([180.0, 0.0, 0.0]).mat("glow").label("Exhaust").pulse(0.15, 0.4),
    ];
    for (i, deg) in [0.0f64, 120.0, 240.0].into_iter().enumerate() {
        let a = deg.to_radians();
        parts.push(p(format!("fin {}", i + 1), "box", [a.sin() * 0.36, -0.85, a.cos() * 0.36], [0.04, 0.6, 0.4], "#e5554f").rot([0.0, deg, 0.0]).label("Fin"));
    }
    parts
}

fn airplane(_: u32) -> Vec<Part> {
    vec![
        p("", "box", [0.0, 0.8, 0.0], [0.8, 0.06, 3.4], "#e8e8e8").tint(),
        p("fuselage", "capsule", [0.1, 0.05, 0.0], [0.5, 3.2, 0.5], "#f2f2f2").rot([0.0, 0.0, 90.0]).label("Fuselage"),
        p("tail", "box", [-1.35, 0.35, 0.0], [0.5, 0.6, 0.05], "#5b8def").label("Tail fin"),
        p("tailplane", "box", [-1.35, 0.1, 0.0], [0.4, 0.04, 1.2], "#e8e8e8").label("Tailplane"),
        p("engines", "cylinder", [0.15, -0.2, 0.8], [0.22, 0.5, 0.22], "#9a9a9a").rot([0.0, 0.0, 90.0]).mat("metal").label("Engines").copies(vec![[0.0, 0.0, -1.6]]),
    ]
}

pub const KITS: &[Kit] = &[
    Kit { id: "server", title: "Server", count: None, build: server },
    Kit { id: "server_rack", title: "Server rack", count: Some(("servers", 6, 1, 12)), build: server_rack },
    Kit { id: "router", title: "Router", count: None, build: router },
    Kit { id: "switch", title: "Network switch", count: None, build: switch },
    Kit { id: "firewall", title: "Firewall", count: None, build: firewall },
    Kit { id: "load_balancer", title: "Load balancer", count: None, build: load_balancer },
    Kit { id: "database", title: "Database", count: Some(("layers", 3, 1, 6)), build: database },
    Kit { id: "cloud", title: "Cloud", count: None, build: cloud },
    Kit { id: "access_point", title: "Wi-Fi", count: None, build: access_point },
    Kit { id: "cell_tower", title: "Cell tower", count: None, build: cell_tower },
    Kit { id: "satellite", title: "Satellite", count: None, build: satellite },
    Kit { id: "person", title: "User", count: None, build: person },
    Kit { id: "desktop", title: "Desktop computer", count: None, build: desktop },
    Kit { id: "monitor", title: "Monitor", count: None, build: monitor },
    Kit { id: "laptop", title: "Laptop", count: None, build: laptop },
    Kit { id: "phone", title: "Phone", count: None, build: phone },
    Kit { id: "tablet", title: "Tablet", count: None, build: tablet },
    Kit { id: "keyboard", title: "Keyboard", count: None, build: keyboard },
    Kit { id: "cpu", title: "Processor (CPU)", count: None, build: cpu },
    Kit { id: "memory", title: "Memory (RAM)", count: None, build: memory },
    Kit { id: "ssd", title: "SSD", count: None, build: ssd },
    Kit { id: "hard_drive", title: "Hard drive", count: None, build: hard_drive },
    Kit { id: "gpu", title: "Graphics card", count: None, build: gpu },
    Kit { id: "motherboard", title: "Motherboard", count: None, build: motherboard },
    Kit { id: "fan", title: "Fan", count: None, build: fan },
    Kit { id: "power_supply", title: "Power supply", count: None, build: power_supply },
    Kit { id: "battery", title: "Battery", count: None, build: battery },
    Kit { id: "office", title: "Office", count: Some(("floors", 4, 1, 10)), build: office },
    Kit { id: "house", title: "House", count: None, build: house },
    Kit { id: "factory", title: "Factory", count: None, build: factory },
    Kit { id: "document", title: "Document", count: None, build: document },
    Kit { id: "container", title: "Container", count: None, build: container },
    Kit { id: "lock", title: "Lock", count: None, build: lock },
    Kit { id: "globe", title: "Earth", count: None, build: globe },
    Kit { id: "car", title: "Car", count: None, build: car },
    Kit { id: "tree", title: "Tree", count: None, build: tree },
    Kit { id: "solar_panel", title: "Solar panel", count: None, build: solar_panel },
    Kit { id: "wind_turbine", title: "Wind turbine", count: None, build: wind_turbine },
    Kit { id: "light_bulb", title: "Light bulb", count: None, build: light_bulb },
    Kit { id: "rocket", title: "Rocket", count: None, build: rocket },
    Kit { id: "airplane", title: "Airplane", count: None, build: airplane },
];

pub fn ids() -> Vec<&'static str> {
    KITS.iter().map(|k| k.id).collect()
}

fn find(id: &str) -> Option<&'static Kit> {
    let id = id.trim().to_lowercase().replace([' ', '-'], "_");
    KITS.iter().find(|k| k.id == id)
}

/// A point in a part's parent frame, in the part's own frame when the part is rotated by `r`
/// degrees (the window turns x, then y, then z, as three.js does for "XYZ"; this undoes it).
fn unrotate(v: [f64; 3], r: [f64; 3]) -> [f64; 3] {
    let (x, y, z) = (-r[0].to_radians(), -r[1].to_radians(), -r[2].to_radians());
    let [a, b, c] = v;
    let (b, c) = (b * x.cos() - c * x.sin(), b * x.sin() + c * x.cos());
    let (a, c) = (a * y.cos() + c * y.sin(), -a * y.sin() + c * y.cos());
    let (a, b) = (a * z.cos() - b * z.sin(), a * z.sin() + b * z.cos());
    [a, b, c]
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().into_iter().flatten().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()
}

fn scaled(v: &Value, s: f64) -> Value {
    match v {
        Value::Number(n) => n.as_f64().map(|x| json!(x * s)).unwrap_or(Value::Null),
        Value::Array(a) => Value::Array(a.iter().map(|x| scaled(x, s)).collect()),
        other => other.clone(),
    }
}

/// The objects a kit request turns into, in the same form as the model's own objects (cleaned
/// afterwards like them). None when `kit` isn't one of ours. `copies` on a kit place whole
/// models ("web 2", "web 3"…), up to eight in all.
pub fn expand(o: &Value, name: &str) -> Option<Vec<Value>> {
    let kit = find(o.get("kit")?.as_str()?)?;
    let count = kit.count.map(|(_, def, lo, hi)| o.get("count").and_then(Value::as_u64).map(|c| c as u32).unwrap_or(def).clamp(lo, hi)).unwrap_or(0);
    let s = o.get("scale").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(1.0).clamp(0.25, 4.0);
    let mut base = nums(&o["at"]);
    base.resize(3, 0.0);
    let mut places = vec![[0.0, 0.0, 0.0]];
    for c in o["copies"].as_array().into_iter().flatten().take(7) {
        let mut c = nums(c);
        c.resize(3, 0.0);
        places.push([c[0], c[1], c[2]]);
    }
    let label = o.get("label").and_then(Value::as_str).map(str::trim).filter(|l| !l.is_empty()).unwrap_or(kit.title);
    let colour = o.get("color").and_then(Value::as_str).filter(|c| !c.trim().is_empty());
    let parts = (kit.build)(count);
    let mut out = vec![];
    for (k, off) in places.iter().enumerate() {
        let me = if k == 0 { name.to_string() } else { format!("{name} {}", k + 1) };
        for part in &parts {
            let mut obj = part.obj.clone();
            for key in ["at", "size", "path", "profile", "outline", "copies"] {
                if let Some(v) = obj.get(key) {
                    let v = scaled(v, s);
                    obj.insert(key.into(), v);
                }
            }
            if let (Some(r), Some(c)) = (obj.get("rotate").map(nums), obj.get("copies").and_then(Value::as_array)) {
                let r = [r[0], r[1], r[2]];
                let local: Vec<Value> = c.iter().map(nums).filter(|v| v.len() == 3).map(|v| json!(unrotate([v[0], v[1], v[2]], r))).collect();
                obj.insert("copies".into(), json!(local));
            }
            if part.tint {
                if let Some(c) = colour {
                    obj.insert("color".into(), json!(c));
                }
            }
            if part.id.is_empty() {
                let at = nums(&obj["at"]);
                obj.insert("at".into(), json!([base[0] + off[0] + at[0], base[1] + off[1] + at[1], base[2] + off[2] + at[2]]));
                obj.insert("name".into(), json!(me));
                obj.insert("label".into(), json!(label));
                obj.insert("kit".into(), json!(kit.id));
                for key in ["rotate", "parent"] {
                    if let Some(v) = o.get(key).filter(|v| !v.is_null()) {
                        obj.insert(key.into(), v.clone());
                    }
                }
                if let Some(m) = o.get("motion").filter(|m| m.as_object().is_some_and(|m| !m.is_empty())) {
                    obj.insert("motion".into(), m.clone());
                }
            } else {
                obj.insert("name".into(), json!(format!("{me} {}", part.id)));
                obj.insert("parent".into(), json!(if part.parent.is_empty() { me.clone() } else { format!("{me} {}", part.parent) }));
                obj.insert("detail".into(), json!(true));
                obj.insert("of".into(), json!(me));
            }
            out.push(Value::Object(obj));
        }
    }
    Some(out)
}

/// For the tool's description: every kit, with what its count means.
pub fn catalogue() -> String {
    KITS.iter()
        .map(|k| match k.count {
            Some((what, def, lo, hi)) => format!("{} (count: {what} {lo}-{hi}, default {def})", k.id),
            None => k.id.to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kit_builds_with_parents_before_their_parts() {
        for kit in KITS {
            for count in [0, 1, 6, 99] {
                let objs = expand(&json!({ "kit": kit.id, "count": count }), "it").unwrap();
                let mut names: Vec<String> = vec![];
                for (i, o) in objs.iter().enumerate() {
                    let n = o["name"].as_str().unwrap().to_string();
                    assert!(!names.contains(&n), "{}: {n} twice", kit.id);
                    if i > 0 {
                        let parent = o["parent"].as_str().unwrap();
                        assert!(names.iter().any(|x| x == parent), "{}: {n}'s parent {parent} comes later", kit.id);
                    }
                    for s in nums(&o["size"]) {
                        assert!(s >= 0.02, "{}: {n} too small", kit.id);
                    }
                    names.push(n);
                }
                assert_eq!(objs[0]["name"], "it");
                assert_eq!(objs[0]["kit"], kit.id);
                assert!(objs.len() <= 20, "{}: {} parts", kit.id, objs.len());
            }
        }
    }

    #[test]
    fn a_kit_stands_on_its_point_takes_its_colour_and_scale_and_repeats() {
        let objs = expand(&json!({ "kit": "Server Rack", "count": 3, "at": [2, 0, -1], "color": "red", "scale": 2, "copies": [[3, 0, 0]], "label": "Web tier" }), "web").unwrap();
        assert_eq!(objs[0]["at"], json!([2.0, 2.6, -1.0]), "the body's centre is above the base point, scaled");
        assert_eq!(objs[0]["color"], "red");
        assert_eq!(objs[0]["label"], "Web tier");
        assert!(objs.iter().any(|o| o["name"] == "web server 3"));
        assert!(!objs.iter().any(|o| o["name"] == "web server 4"));
        let second = objs.iter().find(|o| o["name"] == "web 2").unwrap();
        assert_eq!(second["at"], json!([5.0, 2.6, -1.0]));
        assert!(objs.iter().all(|o| o["name"] == "web" || o["name"] == "web 2" || o["detail"] == true));
        assert!(expand(&json!({ "kit": "toaster" }), "x").is_none());
    }

    #[test]
    fn copies_of_a_turned_part_land_where_they_were_meant() {
        // Wheels are cylinders turned on their side; a copy one unit back (-z) must still be one
        // unit back once the window turns it.
        let back = unrotate([0.0, 0.0, -1.0], [90.0, 0.0, 0.0]);
        assert!((back[0]).abs() < 1e-9 && (back[1] + 1.0).abs() < 1e-9 && back[2].abs() < 1e-9, "{back:?}");
        let car = expand(&json!({ "kit": "car" }), "car").unwrap();
        let wheels = car.iter().find(|o| o["name"] == "car wheels").unwrap();
        assert_eq!(wheels["copies"].as_array().unwrap().len(), 3);
    }
}
