//! The engine's kit (`native/egui-kit`, a copy that is not edited here) and the one part that is this app's alone: the rating badge.
pub use turbo_egui::kit::*;
use egui::{Align2, Color32, Painter, Pos2, Rect, Vec2, pos2};
use serde_json::Value;

/// The rating badge of the web app (`Rating.tsx`, `AvgChip.tsx`): a star, the number in its band's colour and how often it was compared; one size everywhere.
/// `v`: what the client crate's `badge` or `average` answers. It ends at `right` and is centred on `y`; answers how wide it is.
pub fn badge(p: &Painter, k: &Kit, right: f32, y: f32, v: &Value, average: bool, more: i32) -> f32 {
    let wide = if average { 70.0 } else { BADGE };
    let r = Rect::from_min_max(pos2(right - wide, y - 12.0), pos2(right, y + 12.0));
    fill(p, r, 12.0, see(k.p.bg, 0.45));
    rim(p, r, 12.0, 1.0, |_| see(k.p.line, 0.9));
    let ink = match v["band"].as_str().unwrap_or("") { "top" => k.p.top, "good" => k.p.good, "warn" => k.p.warn, "bad" => k.p.bad, _ => k.p.muted };
    let words = v["text"].as_str().unwrap_or("?");
    // what was pressed here counts at once
    let count = match v["count"].as_str().unwrap_or("") { c if more == 0 => c.to_owned(), "1k+" => "1k+".into(), c => Some(c.parse::<i32>().unwrap_or(0) + more).filter(|n| *n > 0).map_or(String::new(), |n| n.to_string()) };
    let mut x = r.left() + if average { 9.0 } else { 7.0 };
    if average { text(p, pos2(x, y), Align2::LEFT_CENTER, "AVG", 8.0, 650.0, k.p.muted, 30.0); x += 20.0; }
    star(p, pos2(x + 5.0, y), 5.5, see(ink, 0.6));
    x += 12.0;
    let end = if count.is_empty() { r.right() - 7.0 } else { r.right() - 21.0 };
    text(p, pos2((x + end) / 2.0, y), Align2::CENTER_CENTER, words, 11.0, 700.0, ink, 40.0);
    if !count.is_empty() { text(p, pos2(r.right() - 13.5, y), Align2::CENTER_CENTER, &count, match count.len() { 1 => 10.0, 2 => 9.0, _ => 7.5 }, 450.0, k.p.muted, 20.0); }
    wide
}
pub const BADGE: f32 = 61.0;
fn star(p: &Painter, c: Pos2, r: f32, ink: Color32) {
    let at = |i: usize| c + Vec2::angled((i as f32 / 10.0 - 0.25) * std::f32::consts::TAU) * if i % 2 == 0 { r } else { r * 0.48 };
    // its middle and its five points, so that nothing is drawn twice
    p.add(egui::Shape::convex_polygon((0..5).map(|i| at(i * 2 + 1)).collect(), ink, egui::Stroke::NONE));
    for i in 0..5 { p.add(egui::Shape::convex_polygon(vec![at((i * 2 + 9) % 10), at(i * 2), at(i * 2 + 1)], ink, egui::Stroke::NONE)); }
}
