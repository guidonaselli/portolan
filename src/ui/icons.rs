//! The stroke icons of the Atlas set, drawn from their SVG path data (24x24 grid, 1.6 stroke) so they scale with the display.
use eframe::egui::{self, Color32, Painter, Pos2, Shape, Stroke, pos2};
use std::collections::HashMap;
use std::sync::OnceLock;

pub fn data(name: &str) -> &'static str {
    match name {
        "quest" => "M6 3h12v18l-6-4-6 4z",
        "item" => "M4 8l8-4 8 4v8l-8 4-8-4z M4 8l8 4 8-4 M12 12v8",
        "monster" => "M12 3a7 7 0 0 0-7 7v7h3l1-2 2 2 2-2 2 2 1-2h3v-7a7 7 0 0 0-7-7z M9 10h.01 M15 10h.01",
        "close" => "M6 6l12 12M18 6L6 18",
        "up" => "M6 14l6-6 6 6",
        "down" => "M6 10l6 6 6-6",
        "right" => "M10 6l6 6-6 6",
        "npc" => "M12 4a3 3 0 1 0 0 6 3 3 0 0 0 0-6z M5 20c0-4 3-6 7-6s7 2 7 6",
        "map" => "M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2z M9 4v14 M15 6v14",
        "problems" => "M12 3l10 18H2z M12 10v5 M12 18h.01",
        "balance" => "M4 20V4 M4 20h16 M7 15l4-4 3 3 5-6",
        "backlog" => "M8 6h12 M8 12h12 M8 18h12 M4 6h.01 M4 12h.01 M4 18h.01",
        "system" => "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z M12 2v3 M12 19v3 M2 12h3 M19 12h3 M5 5l2 2 M17 17l2 2 M19 5l-2 2 M7 17l-2 2",
        "event" => "M5 3v18 M5 4h13l-3 4 3 4H5",
        "calendar" => "M4 6h16v14H4z M4 10h16 M8 3v4 M16 3v4",
        "sourceRef" => "M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z M5 17a3 3 0 0 1 3-3h11",
        "home" => "M3 11l9-7 9 7v9h-6v-6H9v6H3z",
        "check" => "M4 12l5 5L20 6",
        "cross" => "M6 6l12 12M18 6L6 18",
        "hand" => "M12 8a4 4 0 1 0 .01 0",
        "search" => "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z M16 16l5 5",
        "sun" => "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z M12 2v3 M12 19v3 M2 12h3 M19 12h3 M5 5l2 2 M17 17l2 2 M19 5l-2 2 M7 17l-2 2",
        "moon" => "M20 14A8 8 0 1 1 10 4a6 6 0 0 0 10 10z",
        "refresh" => "M20 12a8 8 0 1 1-2.5-5.8 M20 4v5h-5",
        "plus" => "M12 5v14 M5 12h14",
        "minus" => "M5 12h14",
        "minimize" => "M6 12h12",
        "maximize" => "M6 6h12v12H6z",
        "restore" => "M9 6h9v9 M6 9h9v9H6z",
        "fit" => "M4 9V4h5 M15 4h5v5 M20 15v5h-5 M9 20H4v-5",
        _ => "M12 4l8 8-8 8-8-8z",
    }
}

type Poly = (Vec<[f32; 2]>, bool);

fn number(b: &[u8], i: &mut usize) -> Option<f32> {
    while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') {
        *i += 1;
    }
    let s = *i;
    if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
        *i += 1;
    }
    let mut dot = false;
    while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) {
        dot |= b[*i] == b'.';
        *i += 1;
    }
    if *i == s { None } else { std::str::from_utf8(&b[s..*i]).ok()?.parse().ok() }
}

fn arc(p0: [f32; 2], rx: f32, ry: f32, rot: f32, large: bool, sweep: bool, p1: [f32; 2], out: &mut Vec<[f32; 2]>) {
    if rx == 0.0 || ry == 0.0 || p0 == p1 {
        out.push(p1);
        return;
    }
    let (sin, cos) = rot.to_radians().sin_cos();
    let (dx, dy) = ((p0[0] - p1[0]) / 2.0, (p0[1] - p1[1]) / 2.0);
    let (x1, y1) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    let lam = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lam > 1.0 {
        rx *= lam.sqrt();
        ry *= lam.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut k = (num / den).max(0.0).sqrt();
    if large == sweep {
        k = -k;
    }
    let (cxp, cyp) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (cos * cxp - sin * cyp + (p0[0] + p1[0]) / 2.0, sin * cxp + cos * cyp + (p0[1] + p1[1]) / 2.0);
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let th1 = ang(1.0, 0.0, (x1 - cxp) / rx, (y1 - cyp) / ry);
    let mut dth = ang((x1 - cxp) / rx, (y1 - cyp) / ry, (-x1 - cxp) / rx, (-y1 - cyp) / ry);
    if !sweep && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    }
    if sweep && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    let n = ((dth.abs() / std::f32::consts::TAU) * 28.0).ceil().max(3.0) as usize;
    for s in 1..=n {
        let t = th1 + dth * s as f32 / n as f32;
        let (st, ct) = t.sin_cos();
        out.push([cos * rx * ct - sin * ry * st + cx, sin * rx * ct + cos * ry * st + cy]);
    }
}

fn parse(d: &str) -> Vec<Poly> {
    let b = d.as_bytes();
    let (mut i, mut polys, mut cur): (usize, Vec<Poly>, Vec<[f32; 2]>) = (0, vec![], vec![]);
    let (mut pos, mut start, mut cmd) = ([0.0f32; 2], [0.0f32; 2], b'M');
    let flush = |cur: &mut Vec<[f32; 2]>, closed: bool, polys: &mut Vec<Poly>| {
        if !cur.is_empty() {
            polys.push((std::mem::take(cur), closed));
        }
    };
    loop {
        while i < b.len() && (b[i] == b' ' || b[i] == b',') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
            if cmd == b'Z' || cmd == b'z' {
                flush(&mut cur, true, &mut polys);
                pos = start;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { pos } else { [0.0, 0.0] };
        let mut n = || number(b, &mut i);
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let (Some(x), Some(y)) = (n(), n()) else { break };
                flush(&mut cur, false, &mut polys);
                pos = [base[0] + x, base[1] + y];
                start = pos;
                cur.push(pos);
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                let (Some(x), Some(y)) = (n(), n()) else { break };
                pos = [base[0] + x, base[1] + y];
                cur.push(pos);
            }
            b'H' => {
                let Some(x) = n() else { break };
                pos[0] = if rel { pos[0] + x } else { x };
                cur.push(pos);
            }
            b'V' => {
                let Some(y) = n() else { break };
                pos[1] = if rel { pos[1] + y } else { y };
                cur.push(pos);
            }
            b'C' => {
                let v: Vec<Option<f32>> = (0..6).map(|_| n()).collect();
                if v.iter().any(Option::is_none) {
                    break;
                }
                let v: Vec<f32> = v.into_iter().flatten().collect();
                let p = [pos, [base[0] + v[0], base[1] + v[1]], [base[0] + v[2], base[1] + v[3]], [base[0] + v[4], base[1] + v[5]]];
                for s in 1..=12 {
                    let t = s as f32 / 12.0;
                    let u = 1.0 - t;
                    let f = |k: usize| u * u * u * p[0][k] + 3.0 * u * u * t * p[1][k] + 3.0 * u * t * t * p[2][k] + t * t * t * p[3][k];
                    cur.push([f(0), f(1)]);
                }
                pos = p[3];
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot)) = (n(), n(), n()) else { break };
                let flag = |b: &[u8], i: &mut usize| -> Option<bool> {
                    while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') {
                        *i += 1;
                    }
                    let c = *b.get(*i)?;
                    *i += 1;
                    Some(c == b'1')
                };
                let (Some(large), Some(sweep)) = (flag(b, &mut i), flag(b, &mut i)) else { break };
                let (Some(x), Some(y)) = (number(b, &mut i), number(b, &mut i)) else { break };
                let end = [base[0] + x, base[1] + y];
                arc(pos, rx, ry, rot, large, sweep, end, &mut cur);
                pos = end;
            }
            _ => break,
        }
    }
    flush(&mut cur, false, &mut polys);
    polys
}

fn polys(name: &str) -> &'static [Poly] {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<String, &'static Vec<Poly>>>> = OnceLock::new();
    let mut m = CACHE.get_or_init(Default::default).lock().unwrap();
    m.entry(name.to_string()).or_insert_with(|| Box::leak(Box::new(parse(data(name))))).as_slice()
}

/// Draws `name` centred on `center`, `size` points wide.
pub fn paint(painter: &Painter, center: Pos2, size: f32, name: &str, color: Color32) {
    let k = size / 24.0;
    let w = (1.6 * k).max(1.2);
    let at = |p: &[f32; 2]| pos2(center.x + (p[0] - 12.0) * k, center.y + (p[1] - 12.0) * k);
    for (pts, closed) in polys(name) {
        let span = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
        if pts.len() <= 2 && (span.1 - span.0) < 0.1 && pts.iter().all(|p| (p[1] - pts[0][1]).abs() < 0.1) {
            painter.circle_filled(at(&pts[0]), w * 0.6, color);
            continue;
        }
        let v: Vec<Pos2> = pts.iter().map(at).collect();
        painter.add(if *closed { Shape::closed_line(v, Stroke::new(w, color)) } else { Shape::line(v, Stroke::new(w, color)) });
    }
}

#[allow(dead_code)]
pub fn icon_size() -> f32 {
    egui::TextStyle::Body.resolve(&egui::Style::default()).size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_parses_into_at_least_one_stroke() {
        for n in ["quest", "item", "monster", "close", "npc", "map", "problems", "balance", "backlog", "system", "event", "calendar", "sourceRef", "home", "hand", "search", "moon", "sun", "refresh", "fit", "minimize", "maximize", "restore"] {
            assert!(!parse(data(n)).is_empty(), "{n}");
        }
    }

    #[test]
    fn an_arc_ends_where_the_path_says() {
        let p = parse("M12 8a4 4 0 1 0 .01 0");
        let last = p[0].0.last().unwrap();
        assert!((last[0] - 12.01).abs() < 0.01 && (last[1] - 8.0).abs() < 0.01);
        let q = parse("M6 3h12v18l-6-4-6 4z");
        assert_eq!((q[0].1, q[0].0.len()), (true, 5), "{:?}", q[0].0);
    }
}
