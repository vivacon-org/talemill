//! Art packs: props as SVG, loaded from packs/ at start. Drop a file in and
//! scripts can use it; nothing to compile.
//!
//! - packs/<any>/*.svg            one prop, named after the file
//! - packs/<any>/*.props          many small props: a [name width height] line,
//!                                then SVG elements (ink outline by default)
//! - assets/icons/fluent-flat.json  1,500 icons, used as icon:<name>
use crate::gfx::*;
use crate::stage::State;
use anyhow::{Context, Result};
use skia_safe::{Path, PathBuilder, PathFillType};
use std::collections::{BTreeMap, HashMap};
use std::path::Path as FsPath;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, RwLock};

pub struct Prop {
    id: u32,
    pub w: f32,
    pub h: f32,
    grip: (f32, f32),
    parts: Vec<Part>,
    /// Icons have no outline of their own; we add one around them.
    edge: bool,
}

/// One drawing step, as plain numbers: Skia paths cannot be shared between
/// threads, so every thread builds its own copy once (see [`Prop::paths`]).
struct Part {
    data: Vec<Seg>,
    fill: Option<(u32, f32)>,
    stroke: Option<(u32, f32, f32)>,
    even_odd: bool,
}

#[derive(Clone, Copy)]
enum Seg {
    M(f32, f32),
    L(f32, f32),
    Q(f32, f32, f32, f32),
    C(f32, f32, f32, f32, f32, f32),
    Z,
}

thread_local! {
    static PATHS: RefCell<HashMap<u32, Rc<Vec<Path>>>> = RefCell::new(HashMap::new());
}
static NEXT_ID: AtomicU32 = AtomicU32::new(0);

pub struct Pack {
    props: BTreeMap<String, Arc<Prop>>,
    icons: HashMap<String, String>,
    icon_cache: RwLock<HashMap<String, Option<Arc<Prop>>>>,
}

impl Pack {
    pub fn load(packs: &FsPath, assets: &FsPath) -> Result<Self> {
        let mut props = BTreeMap::new();
        let mut dirs: Vec<_> = std::fs::read_dir(packs).context("packs/ folder")?.flatten().map(|d| d.path()).collect();
        dirs.sort();
        for d in dirs.iter().filter(|d| d.is_dir()) {
            for f in std::fs::read_dir(d)?.flatten().map(|f| f.path()) {
                let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("");
                let stem = f.file_stem().and_then(|e| e.to_str()).unwrap_or("").to_string();
                let text = || std::fs::read_to_string(&f).with_context(|| f.display().to_string());
                match ext {
                    "svg" => {
                        props.insert(stem, Arc::new(parse_svg(&text()?, None).with_context(|| f.display().to_string())?));
                    }
                    "props" => {
                        for (name, p) in parse_props(&text()?).with_context(|| f.display().to_string())? {
                            props.insert(name, Arc::new(p));
                        }
                    }
                    _ => {}
                }
            }
        }
        let raw = std::fs::read_to_string(assets.join("icons/fluent-flat.json")).unwrap_or_else(|_| "{}".into());
        let v: serde_json::Value = serde_json::from_str(&raw)?;
        let icons = v["icons"].as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
        Ok(Self { props, icons, icon_cache: RwLock::new(HashMap::new()) })
    }
    pub fn names(&self) -> Vec<String> {
        self.props.keys().cloned().collect()
    }
    pub fn icon_names(&self) -> Vec<String> {
        let mut v: Vec<_> = self.icons.keys().cloned().collect();
        v.sort();
        v
    }
    pub fn get(&self, name: &str) -> Option<Arc<Prop>> {
        let Some(icon) = name.strip_prefix("icon:") else { return self.props.get(name).cloned() };
        if let Some(p) = self.icon_cache.read().ok()?.get(icon) {
            return p.clone();
        }
        let made = self.icons.get(icon).and_then(|body| {
            let doc = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32' width='256' height='256'>{body}</svg>");
            let mut p = parse_svg(&doc, None).ok()?;
            p.edge = true;
            Some(Arc::new(p))
        });
        self.icon_cache.write().ok()?.insert(icon.into(), made.clone());
        made
    }
    /// Draws a prop with the hand at the origin.
    pub fn held(&self, g: &Pen, name: &str, s: &State) {
        if let Some(p) = self.get(name) {
            g.at(-p.grip.0, -p.grip.1, 0.0, 1.0, 1.0, |g| p.paint(g, s));
        }
    }
}

impl Prop {
    /// Draws standing on the origin, centred.
    pub fn draw(&self, g: &Pen, s: &State) {
        g.at(-self.w / 2.0, -self.h, 0.0, 1.0, 1.0, |g| self.paint(g, s));
    }
    fn paths(&self) -> Rc<Vec<Path>> {
        PATHS.with(|c| c.borrow_mut().entry(self.id).or_insert_with(|| Rc::new(self.parts.iter().map(|p| build(&p.data, p.even_odd)).collect())).clone())
    }
    fn paint(&self, g: &Pen, s: &State) {
        let paths = self.paths();
        let recolor = s.args.get("color").and_then(|c| hex(c));
        if self.edge {
            let c = self.parts.iter().find_map(|p| p.fill).map_or(CREAM, |f| f.0);
            let w = if g.look.s.outline > 0.0 { 11.0 * (0.4 + 0.6 * g.look.s.outline) } else { 0.0 };
            for p in paths.iter().filter(|_| w > 0.0) {
                g.edge(p, c, w);
            }
        }
        for (p, path) in self.parts.iter().zip(paths.iter()) {
            if let Some((c, a)) = p.fill {
                // 'currentColor'-like: the magic colour takes the color= argument
                let c = if c == 0xff00ff { recolor.unwrap_or(RED) } else { c };
                if a > 0.99 { g.fill(path, c) } else { g.filla(path, c, a) }
            }
            if let Some((c, a, w)) = p.stroke {
                match p.fill {
                    // the outline of a part, not a line of its own
                    Some((f, _)) if c == INK => g.edge(path, if f == 0xff00ff { recolor.unwrap_or(RED) } else { f }, w * g.look.s.outline),
                    _ => g.linea(path, c, w, a),
                }
            }
        }
    }
}

fn parse_props(src: &str) -> Result<Vec<(String, Prop)>> {
    let mut out = vec![];
    let mut cur: Option<(String, f32, f32, Option<(f32, f32)>)> = None;
    let mut body = String::new();
    let flush = |cur: &Option<(String, f32, f32, Option<(f32, f32)>)>, body: &str, out: &mut Vec<(String, Prop)>| -> Result<()> {
        if let Some((n, w, h, grip)) = cur {
            let doc = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {w} {h}' width='{w}' height='{h}'><g stroke='#2b2126' stroke-width='5.5' stroke-linejoin='round' stroke-linecap='round' fill='#fdf6e6'>{body}</g></svg>"
            );
            out.push((n.clone(), parse_svg(&doc, *grip).with_context(|| format!("prop [{n}]"))?));
        }
        Ok(())
    };
    for line in src.lines() {
        let l = line.trim();
        if l.starts_with('#') {
            continue;
        }
        if let Some(h) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            flush(&cur, &body, &mut out)?;
            body.clear();
            let mut it = h.split_whitespace();
            let name = it.next().unwrap_or("").to_string();
            let w = it.next().and_then(|v| v.parse().ok()).context("[name width height]")?;
            let hh = it.next().and_then(|v| v.parse().ok()).context("[name width height]")?;
            let grip = it.next().and_then(|g| g.strip_prefix("grip=")).and_then(|g| g.split_once(',')).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
            cur = Some((name, w, hh, grip));
        } else {
            body.push_str(line);
            body.push('\n');
        }
    }
    flush(&cur, &body, &mut out)?;
    Ok(out)
}

fn parse_svg(src: &str, grip: Option<(f32, f32)>) -> Result<Prop> {
    let tree = usvg::Tree::from_str(src, &usvg::Options::default(), &usvg::Resolvers::default())?;
    let mut parts = vec![];
    walk(tree.root(), 1.0, &mut parts);
    let (w, h) = (tree.size().width(), tree.size().height());
    Ok(Prop { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), w, h, grip: grip.unwrap_or((w / 2.0, h / 2.0)), parts, edge: false })
}

fn walk(group: &usvg::Group, alpha: f32, out: &mut Vec<Part>) {
    let alpha = alpha * group.opacity().get();
    for n in group.children() {
        match n {
            usvg::Node::Group(g) => walk(g, alpha, out),
            usvg::Node::Path(p) => {
                let t = p.abs_transform();
                let data = segments(p.data(), t);
                let scale = (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
                let fill = p.fill().map(|f| (paint_color(f.paint()), f.opacity().get() * alpha));
                let even_odd = p.fill().is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd);
                let stroke = p.stroke().map(|s| (paint_color(s.paint()), s.opacity().get() * alpha, s.width().get() * scale));
                out.push(Part { data, fill, stroke, even_odd });
            }
            _ => {}
        }
    }
}

fn paint_color(p: &usvg::Paint) -> u32 {
    let rgb = |c: usvg::Color| ((c.red as u32) << 16) | ((c.green as u32) << 8) | c.blue as u32;
    // flat look: a gradient becomes its middle colour
    let stops = |s: &[usvg::Stop]| s.get(s.len() / 2).map_or(0x888888, |s| rgb(s.color()));
    match p {
        usvg::Paint::Color(c) => rgb(*c),
        usvg::Paint::LinearGradient(g) => stops(g.stops()),
        usvg::Paint::RadialGradient(g) => stops(g.stops()),
        usvg::Paint::Pattern(_) => 0x888888,
    }
}

fn segments(d: &usvg::tiny_skia_path::Path, t: usvg::Transform) -> Vec<Seg> {
    use usvg::tiny_skia_path::PathSegment as S;
    let at = |p: usvg::tiny_skia_path::Point| (p.x * t.sx + p.y * t.kx + t.tx, p.x * t.ky + p.y * t.sy + t.ty);
    d.segments()
        .map(|s| match s {
            S::MoveTo(p) => Seg::M(at(p).0, at(p).1),
            S::LineTo(p) => Seg::L(at(p).0, at(p).1),
            S::QuadTo(a, p) => Seg::Q(at(a).0, at(a).1, at(p).0, at(p).1),
            S::CubicTo(a, b, p) => Seg::C(at(a).0, at(a).1, at(b).0, at(b).1, at(p).0, at(p).1),
            S::Close => Seg::Z,
        })
        .collect()
}

fn build(d: &[Seg], even_odd: bool) -> Path {
    let mut b = PathBuilder::new();
    if even_odd {
        b.set_fill_type(PathFillType::EvenOdd);
    }
    for s in d {
        match *s {
            Seg::M(x, y) => b.move_to((x, y)),
            Seg::L(x, y) => b.line_to((x, y)),
            Seg::Q(a, c, x, y) => b.quad_to((a, c), (x, y)),
            Seg::C(a, c, e, f, x, y) => b.cubic_to((a, c), (e, f), (x, y)),
            Seg::Z => b.close(),
        };
    }
    b.detach()
}
