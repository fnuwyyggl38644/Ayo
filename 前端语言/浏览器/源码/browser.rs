//! Self-drawn browser for Ayo.
//! Everything on screen is painted with the local FrameBuffer primitives and
//! CoreText.  No web document, style sheet, script runner or embedded web view
//! is used.  The same paint function feeds the native window and PPM export.

#![allow(dead_code, unused_variables, unused_mut, unused_assignments, unused_imports)]

use crate::frontend::{Action, Brand, Decor, Layout, Theme, Ui};
use crate::gfx::{self, Color, Font, FrameBuffer, Key};
use std::cell::RefCell;
use std::rc::Rc;

struct Metrics {
    w: f32,
    h: f32,
    s: f32,
    pad: f32,
    top_h: f32,
    toolbar_h: f32,
    content_y: f32,
    content_w: f32,
    content_h: f32,
    cmd_y: f32,
    cmd_h: f32,
    status_y: f32,
    status_h: f32,
    gap: f32,
}

impl Metrics {
    fn new(w: f32, h: f32) -> Metrics {
        let s = (w / 1180.0).min(h / 760.0).clamp(0.82, 1.25);
        let pad = 22.0 * s;
        let top_h = 70.0 * s;
        let toolbar_h = 34.0 * s;
        let gap = 10.0 * s;
        let status_h = 20.0 * s;
        let cmd_h = 38.0 * s;
        let bottom_pad = 10.0 * s;
        let status_y = h - status_h - bottom_pad;
        let cmd_y = status_y - cmd_h - 7.0 * s;
        let content_y = top_h + toolbar_h + 2.0 * s;
        let content_bottom = cmd_y - 9.0 * s;
        let content_w = w - 2.0 * pad;
        let content_h = (content_bottom - content_y).max(60.0);
        Metrics {
            w,
            h,
            s,
            pad,
            top_h,
            toolbar_h,
            content_y,
            content_w,
            content_h,
            cmd_y,
            cmd_h,
            status_y,
            status_h,
            gap,
        }
    }
}

fn draw_decor(fb: &mut FrameBuffer, t: &Theme, m: &Metrics, decor: Decor) {
    match decor {
        Decor::Dots => {
            let step = 38.0 * m.s;
            let mut y = m.top_h + 20.0 * m.s;
            while y < m.h {
                let mut x = 18.0 * m.s;
                while x < m.w {
                    fb.fill_circle(x, y, 1.6 * m.s, t.accent.with_alpha(38));
                    x += step;
                }
                y += step;
            }
        }
        Decor::Grid => {
            let step = 52.0 * m.s;
            let mut x = tab_start_x(m);
            while x < m.w {
                fb.line(x, 0.0, x, m.h, 1.0, t.border.with_alpha(34));
                x += step;
            }
            let mut y = 0.0;
            while y < m.h {
                fb.line(0.0, y, m.w, y, 1.0, t.border.with_alpha(30));
                y += step;
            }
        }
        Decor::Bands => {
            let band = 74.0 * m.s;
            let mut x = -band * 0.5;
            let mut i = 0;
            while x < m.w {
                if i % 2 == 0 {
                    fb.fill_rect(x, 0.0, band, m.h, t.accent.with_alpha(12));
                }
                x += band;
                i += 1;
            }
        }
        Decor::Rings => {
            let cx = m.w - 60.0 * m.s;
            let cy = m.top_h + 30.0 * m.s;
            let base = 180.0 * m.s;
            for i in 0..4 {
                fb.stroke_circle(cx, cy, base + i as f32 * 46.0 * m.s, t.accent.with_alpha(28), 2.0 * m.s);
            }
            fb.stroke_circle(40.0 * m.s, m.h - 40.0 * m.s, 160.0 * m.s, t.accent2.with_alpha(28), 2.0 * m.s);
            fb.stroke_circle(40.0 * m.s, m.h - 40.0 * m.s, 110.0 * m.s, t.accent2.with_alpha(20), 1.5 * m.s);
        }
        Decor::Rays => {
            let ox = m.w - 60.0 * m.s;
            let oy = m.top_h * 0.5;
            let phi = 0.0f32;
            let _ = phi;
            let mut a = 0.0f32;
            while a < 360.0 {
                let rad = (a + 14.0).to_radians();
                fb.line(
                    ox,
                    oy,
                    ox + rad.cos() * 400.0 * m.s,
                    oy + rad.sin() * 400.0 * m.s,
                    1.2,
                    t.accent2.with_alpha(22),
                );
                a += 12.0;
            }
            fb.stroke_circle(ox, oy, 130.0 * m.s, t.accent.with_alpha(28), 2.0 * m.s);
        }
        Decor::Arcs => {
            let cx = 80.0 * m.s;
            let cy = m.h + 30.0 * m.s;
            for i in 0..4 {
                fb.fill_arc_ring(cx, cy, 180.0 * m.s + i as f32 * 44.0 * m.s, 196.0 * m.s + i as f32 * 44.0 * m.s, -90.0, 90.0, t.accent.with_alpha(26));
            }
            let cx2 = m.w - 30.0 * m.s;
            let cy2 = m.top_h * 0.2;
            for i in 0..3 {
                fb.fill_arc_ring(cx2, cy2, 150.0 * m.s + i as f32 * 38.0 * m.s, 166.0 * m.s + i as f32 * 38.0 * m.s, 90.0, 90.0, t.accent2.with_alpha(22));
            }
        }
    }
}

fn tab_start_x(m: &Metrics) -> f32 {
    m.pad + 30.0 * m.s
}

fn draw_topbar(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics, ui: &Ui) {
    let brand = &ui.brand;
    fb.line(0.0, m.top_h, m.w, m.top_h, 1.0, t.border.with_alpha(150));
    let mark = 42.0 * m.s;
    let my = (m.top_h - mark) * 0.5;
    draw_brand(fb, t, brand, m.pad, my, mark);
    let tx = m.pad + mark + 14.0 * m.s;
    let addr = b.address();
    let addr_font = 11.0 * m.s;
    let addr_w = (gfx::measure(&addr, addr_font, Font::Mono) + 60.0 * m.s).min(m.w * 0.42).max(150.0 * m.s);
    let addr_x = m.w - m.pad - addr_w;
    let title_max = (addr_x - tx - 16.0 * m.s).max(80.0);
    fb.text_clipped(tx, 12.0 * m.s, &brand.language, 25.0 * m.s, t.text, Font::DisplayBold, title_max);
    let sub = format!("{}  ·  {}", brand.native.to_uppercase(), brand.tagline);
    fb.text_clipped(tx, 42.0 * m.s, &sub, 10.2 * m.s, t.dim, Font::Sans, title_max);
    let pill_y = (m.top_h - 30.0 * m.s) * 0.5;
    fb.fill_rounded(addr_x, pill_y, addr_w, 30.0 * m.s, 15.0 * m.s, t.panel_alt);
    fb.stroke_rounded(addr_x, pill_y, addr_w, 30.0 * m.s, 15.0 * m.s, t.border, 1.0);
    fb.fill_circle(addr_x + 16.0 * m.s, pill_y + 15.0 * m.s, 3.5 * m.s, t.accent2);
    fb.text_clipped(addr_x + 27.0 * m.s, pill_y + 7.0 * m.s, &addr, addr_font, t.dim, Font::Mono, addr_w - 38.0 * m.s);
}

fn draw_brand(fb: &mut FrameBuffer, t: &Theme, brand: &Brand, x: f32, y: f32, size: f32) {
    let font_size = size * 0.42;
    let mono_w = gfx::measure(&brand.monogram, font_size, Font::DisplayBold);
    let mx = x + (size - mono_w) * 0.5;
    let my = y + size * 0.23;
    match brand.shape {
        0 => {
            fb.fill_rounded(x, y, size, size, size * 0.28, t.accent);
            fb.text_clipped(x + 1.0, my, &brand.monogram, font_size, t.on_accent, Font::DisplayBold, size - 2.0);
        }
        1 => {
            fb.fill_circle(x + size * 0.5, y + size * 0.5, size * 0.5, t.accent);
            fb.stroke_circle(x + size * 0.5, y + size * 0.5, size * 0.46, t.accent2, 1.5);
            fb.text(x + (size - mono_w) * 0.5, my, &brand.monogram, font_size, t.on_accent, Font::DisplayBold);
            let _ = mx;
        }
        2 => {
            fb.fill_rounded(x, y, size, size, size * 0.3, t.panel);
            fb.stroke_rounded(x, y, size, size, size * 0.3, t.accent, 2.0);
            fb.fill_rounded(x + size * 0.18, y + size * 0.18, size * 0.64, size * 0.64, size * 0.18, t.accent.with_alpha(40));
            fb.text(x + (size - mono_w) * 0.5, my, &brand.monogram, font_size, t.accent, Font::DisplayBold);
        }
        3 => {
            fb.fill_rounded(x, y, size, size, size * 0.26, t.accent);
            fb.fill_circle(x + size * 0.78, y + size * 0.22, size * 0.16, t.accent2);
            fb.text(x + (size - mono_w) * 0.5, my, &brand.monogram, font_size, t.on_accent, Font::DisplayBold);
        }
        _ => {
            fb.fill_rounded(x, y, size, size, size * 0.22, t.panel_alt);
            fb.fill_rect(x + size * 0.16, y + size * 0.18, size * 0.12, size * 0.64, t.accent);
            fb.fill_rect(x + size * 0.36, y + size * 0.18, size * 0.12, size * 0.64, t.accent2);
            fb.fill_rect(x + size * 0.56, y + size * 0.18, size * 0.28, size * 0.64, t.dim);
            fb.text(x + (size - mono_w) * 0.5, my, &brand.monogram, font_size, t.on_accent, Font::DisplayBold);
        }
    }
}

fn draw_toolbar(fb: &mut FrameBuffer, t: &Theme, m: &Metrics, ui: &Ui) {
    let labels = ui.commands.toolbar();
    let y = m.top_h + 4.0 * m.s;
    let h = 25.0 * m.s;
    let font = 10.6 * m.s;
    let mut x = m.pad;
    let limit = m.w - m.pad;
    for (i, label) in labels.iter().enumerate() {
        let w = gfx::measure(label, font, Font::SansBold) + 22.0 * m.s;
        if x + w > limit {
            break;
        }
        if i == 0 {
            fb.fill_rounded(x, y, w, h, h * 0.5, t.accent);
            fb.text(x + 11.0 * m.s, y + 6.2 * m.s, label, font, t.on_accent, Font::SansBold);
        } else {
            fb.fill_rounded(x, y, w, h, h * 0.5, t.panel);
            fb.stroke_rounded(x, y, w, h, h * 0.5, t.border.with_alpha(150), 1.0);
            fb.text(x + 11.0 * m.s, y + 6.2 * m.s, label, font, t.dim, Font::Sans);
        }
        x += w + 6.0 * m.s;
    }
}

fn draw_panel(fb: &mut FrameBuffer, t: &Theme, m: &Metrics, x: f32, y: f32, w: f32, h: f32, title: &str, right: Option<&str>) -> (f32, f32, f32, f32) {
    if w < 40.0 || h < 44.0 {
        return (x + 6.0, y + 6.0, (w - 12.0).max(0.0), (h - 12.0).max(0.0));
    }
    let radius = 14.0 * m.s;
    fb.shadow(x, y, w, h, radius, 10.0 * m.s, 70);
    fb.fill_rounded(x, y, w, h, radius, t.panel);
    fb.stroke_rounded(x, y, w, h, radius, t.border, 1.0);
    let header_h = 31.0 * m.s;
    let title_upper = title.to_uppercase();
    let title_size = 9.8 * m.s;
    let mut title_w = w - 32.0 * m.s;
    if let Some(rt) = right {
        let rw = gfx::measure(rt, 9.5 * m.s, Font::Mono) + 8.0 * m.s;
        title_w -= rw;
        fb.text_clipped_right(x + w - 16.0 * m.s, y + 11.5 * m.s, rt, 9.5 * m.s, t.dim, Font::Mono, rw);
    }
    fb.fill_rect(x + 16.0 * m.s, y + 12.5 * m.s, 2.0 * m.s, 11.0 * m.s, t.accent2);
    fb.text_clipped(x + 23.0 * m.s, y + 11.5 * m.s, &title_upper, title_size, t.accent2, Font::SansBold, title_w - 7.0 * m.s);
    fb.line(x + 1.0, y + header_h, x + w - 1.0, y + header_h, 1.0, t.border.with_alpha(160));
    (x + 16.0 * m.s, y + header_h + 9.0 * m.s, w - 32.0 * m.s, h - header_h - 16.0 * m.s)
}

fn draw_examples_side(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics, x: f32, y: f32, w: f32, h: f32) {
    let (ix, iy, iw, ih) = draw_panel(fb, t, m, x, y, w, h, &b.ui.labels.examples, None);
    let row_h = 27.0 * m.s;
    let gap = 5.0 * m.s;
    let mut cy = iy;
    for (i, (name, _)) in b.examples.iter().enumerate() {
        if cy + row_h > iy + ih {
            break;
        }
        let selected = i == b.selected;
        if selected {
            fb.fill_rounded(ix, cy, iw, row_h, 8.0 * m.s, t.accent);
        } else {
            fb.fill_rounded(ix, cy, iw, row_h, 8.0 * m.s, t.panel_alt);
        }
        let num = format!("{:02}", i + 1);
        let num_col = if selected { t.on_accent } else { t.accent2 };
        let name_col = if selected { t.on_accent } else { t.text };
        fb.text(ix + 9.0 * m.s, cy + 6.4 * m.s, &num, 10.0 * m.s, num_col, Font::MonoBold);
        fb.text_clipped(ix + 30.0 * m.s, cy + 6.2 * m.s, name, 11.2 * m.s, name_col, if selected { Font::SansBold } else { Font::Sans }, iw - 36.0 * m.s);
        cy += row_h + gap;
    }
}

fn draw_tabs(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics, x: f32, y: f32, w: f32) {
    let label = b.ui.labels.examples.to_uppercase();
    let lw = gfx::measure(&label, 9.5 * m.s, Font::SansBold);
    fb.text(x, y + 9.0 * m.s, &label, 9.5 * m.s, t.dim, Font::SansBold);
    let mut tx = x + lw + 14.0 * m.s;
    let h = 28.0 * m.s;
    for (i, (name, _)) in b.examples.iter().enumerate() {
        let text = format!("{:02}  {}", i + 1, name);
        let tw = gfx::measure(&text, 11.0 * m.s, Font::SansBold) + 22.0 * m.s;
        if tx + tw > x + w {
            break;
        }
        let selected = i == b.selected;
        if selected {
            fb.fill_rounded(tx, y, tw, h, 9.0 * m.s, t.accent);
            fb.text(tx + 11.0 * m.s, y + 7.0 * m.s, &text, 11.0 * m.s, t.on_accent, Font::SansBold);
        } else {
            fb.fill_rounded(tx, y, tw, h, 9.0 * m.s, t.panel_alt);
            fb.stroke_rounded(tx, y, tw, h, 9.0 * m.s, t.border.with_alpha(160), 1.0);
            fb.text(tx + 11.0 * m.s, y + 7.0 * m.s, &text, 11.0 * m.s, t.dim, Font::Sans);
        }
        tx += tw + 7.0 * m.s;
    }
}

fn draw_deck(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics, x: f32, y: f32, w: f32, h: f32) {
    let count = b.examples.len().max(1);
    let gap = 8.0 * m.s;
    let cw = (w - gap * (count as f32 - 1.0)) / count as f32;
    for (i, (name, _)) in b.examples.iter().enumerate() {
        let cx = x + i as f32 * (cw + gap);
        let selected = i == b.selected;
        let fill = if selected { t.accent.with_alpha(42) } else { t.panel };
        fb.fill_rounded(cx, y, cw, h, 10.0 * m.s, fill);
        fb.stroke_rounded(cx, y, cw, h, 10.0 * m.s, if selected { t.accent } else { t.border }, if selected { 1.6 } else { 1.0 });
        let num = format!("{:02}", i + 1);
        fb.text(cx + 12.0 * m.s, y + 10.0 * m.s, &num, 10.0 * m.s, t.accent2, Font::MonoBold);
        fb.text_clipped(cx + 36.0 * m.s, y + 9.0 * m.s, name, 11.5 * m.s, if selected { t.text } else { t.dim }, if selected { Font::SansBold } else { Font::Sans }, cw - 48.0 * m.s);
        fb.text_clipped(cx + 12.0 * m.s, y + 30.0 * m.s, &b.ui.copy.example_word, 9.5 * m.s, t.dim, Font::Mono, cw - 24.0 * m.s);
    }
}

fn draw_cheats(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics, x: f32, y: f32, w: f32, h: f32) {
    let title = format!("{} · {}", b.ui.labels.builtins, b.ui.labels.syntax);
    let (ix, iy, iw, ih) = draw_panel(fb, t, m, x, y, w, h, &title, None);
    let row_h = 21.0 * m.s;
    let mut cy = iy;
    let max_rows = ((ih / row_h).floor() as usize).max(1);
    for (i, cheat) in b.ui.cheats.iter().enumerate() {
        if i >= max_rows {
            break;
        }
        let name = &cheat.call;
        let desc = &cheat.meaning;
        let name_w = gfx::measure(name, 10.8 * m.s, Font::MonoBold).min(iw * 0.42);
        fb.text_clipped(ix, cy, name, 10.8 * m.s, t.accent2, Font::MonoBold, iw * 0.42);
        fb.text_clipped(ix + name_w + 9.0 * m.s, cy, desc, 10.2 * m.s, t.dim, Font::Sans, iw - name_w - 9.0 * m.s);
        cy += row_h;
    }
}

fn highlight_spans(line: &str, keywords: &[&str], comment_prefix: &str) -> (Vec<(String, usize)>, String) {
    let chars: Vec<char> = line.chars().collect();
    let cp: Vec<char> = comment_prefix.chars().collect();
    let mut spans: Vec<(String, usize)> = Vec::new();
    let mut cur = String::new();
    let mut cur_kind = 0usize;
    let mut i = 0usize;
    let mut in_string = false;
    let mut string_buf = String::new();
    let mut comment_start: Option<usize> = None;
    while i < chars.len() {
        if !cp.is_empty() && !in_string && i + cp.len() <= chars.len() && chars[i..i + cp.len()] == cp[..] {
            comment_start = Some(i);
            break;
        }
        let c = chars[i];
        if in_string {
            string_buf.push(c);
            if c == '\\' && i + 1 < chars.len() {
                i += 1;
                string_buf.push(chars[i]);
            } else if c == '"' {
                if !cur.is_empty() {
                    spans.push((std::mem::take(&mut cur), cur_kind));
                }
                spans.push((std::mem::take(&mut string_buf), 3));
                in_string = false;
                cur_kind = 0;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            if !cur.is_empty() {
                spans.push((std::mem::take(&mut cur), cur_kind));
            }
            in_string = true;
            string_buf.push('"');
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_') {
                i += 1;
            }
            if !cur.is_empty() && cur_kind != 2 {
                spans.push((std::mem::take(&mut cur), cur_kind));
            }
            cur_kind = 2;
            cur.extend(chars[start..i].iter());
            continue;
        }
        if is_word_char(c) {
            let start = i;
            while i < chars.len() && is_word_char(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let is_kw = keywords.iter().any(|k| *k == word);
            if !cur.is_empty() && cur_kind != (if is_kw { 1 } else { 0 }) {
                spans.push((std::mem::take(&mut cur), cur_kind));
            }
            cur_kind = if is_kw { 1 } else { 0 };
            cur.push_str(&word);
            continue;
        }
        if !cur.is_empty() && cur_kind != 0 {
            spans.push((std::mem::take(&mut cur), cur_kind));
        }
        cur_kind = 0;
        cur.push(c);
        i += 1;
    }
    if in_string {
        if !cur.is_empty() {
            spans.push((std::mem::take(&mut cur), cur_kind));
        }
        spans.push((string_buf, 3));
    }
    if !cur.is_empty() {
        spans.push((cur, cur_kind));
    }
    let comment = if let Some(idx) = comment_start {
        chars[idx..].iter().collect()
    } else {
        String::new()
    };
    (spans, comment)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
        || c == '_'
        || ('\u{0300}'..='\u{036F}').contains(&c)
        || ('\u{1780}'..='\u{17FF}').contains(&c)
}

fn span_color(kind: usize, t: &Theme) -> Color {
    match kind {
        1 => t.accent,
        2 => t.accent2,
        3 => t.syntax_string,
        4 => t.dim,
        _ => t.text,
    }
}

fn draw_code(fb: &mut FrameBuffer, t: &Theme, m: &Metrics, x: f32, y: f32, w: f32, h: f32, source: &str, ui: &Ui) {
    let line_h = 19.0 * m.s;
    let font_size = 12.2 * m.s;
    let max_lines = ((h / line_h).floor() as usize).max(1);
    let gutter = 34.0 * m.s;
    let code_w = (w - gutter).max(20.0);
    for (i, line) in source.lines().take(max_lines).enumerate() {
        let ly = y + i as f32 * line_h;
        let ln = format!("{}", i + 1);
        fb.text_clipped_right(x + gutter - 9.0 * m.s, ly, &ln, 10.4 * m.s, t.dim.with_alpha(200), Font::Mono, gutter - 10.0 * m.s);
        let (spans, comment) = highlight_spans(line, crate::KEYWORDS, crate::COMMENT_PREFIX);
        let mut cx = x + gutter;
        let limit = x + gutter + code_w;
        for (text, kind) in spans {
            if cx >= limit {
                break;
            }
            let available = limit - cx;
            let width = gfx::measure(&text, font_size, Font::Mono);
            if width <= available {
                cx += fb.text(cx, ly, &text, font_size, span_color(kind, t), Font::Mono);
            } else {
                fb.text_clipped(cx, ly, &text, font_size, span_color(kind, t), Font::Mono, available);
                cx = limit;
                break;
            }
        }
        if !comment.is_empty() && cx < limit {
            fb.text_clipped(cx, ly, &comment, font_size, t.dim, Font::Mono, limit - cx);
        }
    }
    if source.is_empty() {
        fb.text(x, y, &ui.copy.empty_source, font_size, t.dim, Font::Mono);
    }
}

fn draw_source_panel(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics, x: f32, y: f32, w: f32, h: f32) {
    let (ix, iy, iw, ih) = draw_panel(fb, t, m, x, y, w, h, &b.ui.labels.source, if b.edit_mode { Some(b.ui.commands.finish_edit.word.as_str()) } else { None });
    let shown = if b.edit_mode { b.edit_buffer.as_str() } else { b.source.as_str() };
    draw_code(fb, t, m, ix, iy, iw, ih, shown, &b.ui);
}

fn draw_output_panel(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics, x: f32, y: f32, w: f32, h: f32) {
    let (ix, iy, iw, ih) = draw_panel(fb, t, m, x, y, w, h, &b.ui.labels.output, None);
    let line_h = 18.2 * m.s;
    let font_size = 11.8 * m.s;
    let max_lines = ((ih / line_h).floor() as usize).max(1);
    if b.output.is_empty() && !b.has_error {
        fb.text_clipped(ix, iy, &b.ui.copy.empty_output, font_size, t.dim, Font::Mono, iw);
        return;
    }
    let wrapped = gfx::wrap_text(&b.output, font_size, Font::Mono, iw);
    let color = if b.has_error { t.err } else { t.text };
    for (i, line) in wrapped.iter().take(max_lines).enumerate() {
        fb.text_clipped(ix, iy + i as f32 * line_h, line, font_size, color, Font::Mono, iw);
    }
}

fn draw_command(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics) {
    let x = m.pad;
    let y = m.cmd_y;
    let w = m.content_w;
    let h = m.cmd_h;
    fb.fill_rounded(x, y, w, h, 11.0 * m.s, t.panel);
    fb.stroke_rounded(x, y, w, h, 11.0 * m.s, t.accent.with_alpha(170), 1.2);
    let prompt = &b.ui.copy.prompt;
    fb.text(x + 14.0 * m.s, y + 8.0 * m.s, prompt, 16.0 * m.s, t.accent, Font::DisplayBold);
    let text_x = x + 36.0 * m.s;
    let available = w - 52.0 * m.s;
    let hint = if b.edit_mode { &b.ui.copy.hint_edit } else { &b.ui.copy.hint_idle };
    if b.input.is_empty() {
        fb.text_clipped(text_x, y + 9.0 * m.s, hint, 11.4 * m.s, t.dim, Font::Sans, available - 8.0 * m.s);
    } else {
        let shown = fb.text_clipped(text_x, y + 9.0 * m.s, &b.input, 12.2 * m.s, t.text, Font::Mono, available - 8.0 * m.s);
        let cx = (text_x + shown + 2.0 * m.s).min(x + w - 14.0 * m.s);
        fb.fill_rect(cx, y + 9.0 * m.s, 1.6, 17.0 * m.s, t.accent);
    }
}

fn draw_status(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics) {
    let y = m.status_y;
    fb.line(m.pad, y - 4.0 * m.s, m.w - m.pad, y - 4.0 * m.s, 1.0, t.border.with_alpha(120));
    let col = if b.has_error { t.err } else { t.dim };
    let status = b.status.as_str();
    let right = format!("{:02}/{:02}  ·  {} {}", b.selected + 1, b.examples.len().max(1), b.line_count(), b.ui.labels.lines);
    let rw = gfx::measure(&right, 10.0 * m.s, Font::Mono) + 12.0 * m.s;
    fb.text_clipped(m.pad, y + 2.0 * m.s, status, 10.6 * m.s, col, Font::Mono, (m.w - 2.0 * m.pad - rw).max(20.0));
    fb.text_clipped_right(m.w - m.pad, y + 2.0 * m.s, &right, 10.0 * m.s, t.dim, Font::Mono, rw);
}

fn draw_help(fb: &mut FrameBuffer, b: &Browser, t: &Theme, m: &Metrics) {
    fb.fill_rect(0.0, 0.0, m.w, m.h, Color::rgba(0, 0, 0, 150));
    let cw = (m.w * 0.78).max(420.0).min(m.w - 2.0 * m.pad);
    let ch = (m.h * 0.82).max(300.0).min(m.h - 2.0 * m.pad);
    let x = (m.w - cw) * 0.5;
    let y = (m.h - ch) * 0.5;
    let radius = 16.0 * m.s;
    fb.shadow(x, y, cw, ch, radius, 18.0 * m.s, 120);
    fb.fill_rounded(x, y, cw, ch, radius, t.panel);
    fb.stroke_rounded(x, y, cw, ch, radius, t.accent.with_alpha(200), 1.4);
    fb.text_clipped(x + 24.0 * m.s, y + 20.0 * m.s, &b.ui.help.title, 20.0 * m.s, t.text, Font::DisplayBold, cw - 48.0 * m.s);
    let line = format!("{}  ·  {}", b.ui.brand.language, b.ui.brand.native);
    fb.text_clipped(x + 24.0 * m.s, y + 48.0 * m.s, &line, 10.5 * m.s, t.dim, Font::Sans, cw - 48.0 * m.s);
    let content_x = x + 24.0 * m.s;
    let content_w = cw - 48.0 * m.s;
    let mut cy = y + 78.0 * m.s;
    let bottom = y + ch - 26.0 * m.s;
    let line_h = 18.4 * m.s;
    let font = 11.3 * m.s;
    for para in &b.ui.help.lines {
        if cy + line_h > bottom {
            break;
        }
        if para.is_empty() {
            cy += line_h * 0.55;
            continue;
        }
        for wrapped in gfx::wrap_text(para, font, Font::Sans, content_w) {
            if cy + line_h > bottom {
                break;
            }
            fb.text_clipped(content_x, cy, &wrapped, font, t.text, Font::Sans, content_w);
            cy += line_h;
        }
    }
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("")
}

struct Browser {
    ui: Ui,
    examples: Vec<(&'static str, &'static str)>,
    selected: usize,
    source: String,
    output: String,
    input: String,
    status: String,
    has_error: bool,
    help_open: bool,
    edit_mode: bool,
    edit_buffer: String,
}

impl Browser {
    fn new(ui: Ui) -> Browser {
        let examples = crate::examples();
        let source = examples.get(0).map(|e| e.1.to_string()).unwrap_or_default();
        let ready = ui.status.ready.clone();
        Browser {
            ui,
            examples,
            selected: 0,
            source,
            output: String::new(),
            input: String::new(),
            status: ready,
            has_error: false,
            help_open: false,
            edit_mode: false,
            edit_buffer: String::new(),
        }
    }

    fn address(&self) -> String {
        if self.edit_mode {
            format!("{}://scratch", self.ui.brand.scheme)
        } else {
            format!("{}://example/{}", self.ui.brand.scheme, self.selected + 1)
        }
    }

    fn line_count(&self) -> usize {
        let src = if self.edit_mode { &self.edit_buffer } else { &self.source };
        src.lines().count().max(1)
    }

    fn load_example(&mut self, idx: usize) {
        if idx >= self.examples.len() {
            return;
        }
        self.selected = idx;
        self.source = self.examples[idx].1.to_string();
        self.output.clear();
        self.has_error = false;
        self.input.clear();
        self.edit_mode = false;
        self.edit_buffer.clear();
        self.status = self.ui.status.ready.clone();
    }

    fn cycle_example(&mut self, delta: i32) {
        if self.examples.is_empty() {
            return;
        }
        let n = self.examples.len() as i32;
        let idx = (self.selected as i32 + delta).rem_euclid(n) as usize;
        self.load_example(idx);
    }

    fn execute_current(&mut self) {
        let out = crate::execute(&self.source);
        let err_line = out.error.as_ref().map(|e| first_line(e).to_string());
        self.has_error = out.error.is_some();
        self.output = out.output;
        if let Some(err) = out.error {
            if !self.output.is_empty() && !self.output.ends_with('\n') {
                self.output.push('\n');
            }
            self.output.push_str(&err);
        }
        if let Some(line) = err_line {
            self.status = format!("{}: {}", self.ui.status.error, line);
        } else {
            self.status = self.ui.status.ok.clone();
        }
    }

    fn command(&mut self) -> bool {
        let raw = self.input.trim().to_string();
        if raw.is_empty() {
            return false;
        }
        let parts: Vec<&str> = raw.split_whitespace().collect();
        let action = self.ui.commands.action_for(parts[0]);
        match action {
            Some(Action::Execute) => {
                self.input.clear();
                self.execute_current();
            }
            Some(Action::NextExample) => {
                self.input.clear();
                if parts.len() > 1 {
                    match parts[1].parse::<usize>() {
                        Ok(n) if n >= 1 && n <= self.examples.len() => self.load_example(n - 1),
                        _ => {
                            self.status = format!("{}: {}", self.ui.status.unknown, parts[1]);
                            self.has_error = false;
                        }
                    }
                } else {
                    self.cycle_example(1);
                }
            }
            Some(Action::ClearOutput) => {
                self.input.clear();
                self.output.clear();
                self.has_error = false;
                self.status = self.ui.status.cleared.clone();
            }
            Some(Action::ShowHelp) => {
                self.input.clear();
                self.help_open = true;
            }
            Some(Action::BeginEdit) => {
                self.input.clear();
                self.edit_mode = true;
                self.edit_buffer = self.source.clone();
                if !self.edit_buffer.ends_with('\n') {
                    self.edit_buffer.push('\n');
                }
                self.status = self.ui.status.editing.clone();
                self.has_error = false;
            }
            Some(Action::Quit) => {
                self.input.clear();
                return true;
            }
            Some(Action::FinishEdit) | None => {
                self.status = format!("{}: {}", self.ui.status.unknown, parts[0]);
                self.has_error = false;
                self.input.clear();
            }
        }
        false
    }

    fn apply_key(&mut self, key: Key) -> bool {
        if self.help_open {
            if matches!(key, Key::Esc | Key::Enter | Key::Tab) {
                self.help_open = false;
            }
            return false;
        }
        if self.edit_mode {
            match key {
                Key::Esc => {
                    self.edit_mode = false;
                    self.edit_buffer.clear();
                    self.input.clear();
                    self.status = self.ui.status.ready.clone();
                    self.has_error = false;
                }
                Key::Enter => {
                    let cmd = self.input.trim().to_lowercase();
                    if cmd == self.ui.commands.finish_edit.word.to_lowercase() {
                        self.source = self.edit_buffer.clone();
                        self.edit_mode = false;
                        self.edit_buffer.clear();
                        self.input.clear();
                        self.output.clear();
                        self.has_error = false;
                        self.status = self.ui.status.saved.clone();
                    } else {
                        self.edit_buffer.push_str(&self.input);
                        self.edit_buffer.push('\n');
                        self.input.clear();
                    }
                }
                Key::Backspace => {
                    if self.input.is_empty() {
                        self.edit_buffer.pop();
                    } else {
                        self.input.pop();
                    }
                }
                Key::Char(c) => self.input.push(c),
                _ => {}
            }
            return false;
        }
        match key {
            Key::Char(c) => self.input.push(c),
            Key::Backspace => {
                self.input.pop();
            }
            Key::Esc => {
                self.input.clear();
            }
            Key::Tab => {
                self.cycle_example(1);
            }
            Key::Up | Key::Left => {
                self.cycle_example(-1);
            }
            Key::Down | Key::Right => {
                self.cycle_example(1);
            }
            Key::Enter => {
                return self.command();
            }
        }
        false
    }

    fn paint(&self, fb: &mut FrameBuffer) {
        let t = &self.ui.theme;
        let m = Metrics::new(fb.width() as f32, fb.height() as f32);
        fb.gradient_rect(0.0, 0.0, m.w, m.h, t.bg_top, t.bg_bottom, true);
        draw_decor(fb, t, &m, self.ui.decor);
        draw_topbar(fb, self, t, &m, &self.ui);
        draw_toolbar(fb, t, &m, &self.ui);

        let gap = m.gap;
        match self.ui.layout {
            Layout::Split => {
                let side_w = (m.content_w * 0.25).clamp(190.0, 300.0);
                let side_h = m.content_h;
                let ex_h = (side_h * 0.40).max(90.0);
                draw_examples_side(fb, self, t, &m, m.pad, m.content_y, side_w, ex_h);
                draw_cheats(fb, self, t, &m, m.pad, m.content_y + ex_h + gap, side_w, (side_h - ex_h - gap).max(50.0));
                let rx = m.pad + side_w + gap;
                let rw = m.content_w - side_w - gap;
                let editor_h = (m.content_h - gap) * 0.57;
                draw_source_panel(fb, self, t, &m, rx, m.content_y, rw, editor_h);
                draw_output_panel(fb, self, t, &m, rx, m.content_y + editor_h + gap, rw, m.content_h - editor_h - gap);
            }
            Layout::Tabs => {
                let tabs_h = 36.0 * m.s;
                draw_tabs(fb, self, t, &m, m.pad, m.content_y, m.content_w);
                let body_y = m.content_y + tabs_h + gap;
                let body_h = m.content_h - tabs_h - gap;
                let side_w = (m.content_w * 0.25).clamp(190.0, 300.0);
                let left_w = m.content_w - side_w - gap;
                let editor_h = (body_h - gap) * 0.56;
                draw_source_panel(fb, self, t, &m, m.pad, body_y, left_w, editor_h);
                draw_output_panel(fb, self, t, &m, m.pad, body_y + editor_h + gap, left_w, body_h - editor_h - gap);
                draw_cheats(fb, self, t, &m, m.pad + left_w + gap, body_y, side_w, body_h);
            }
            Layout::Twin => {
                let tabs_h = 36.0 * m.s;
                draw_tabs(fb, self, t, &m, m.pad, m.content_y, m.content_w);
                let body_y = m.content_y + tabs_h + gap;
                let body_h = m.content_h - tabs_h - gap;
                let left_w = (m.content_w - gap) * 0.56;
                let right_x = m.pad + left_w + gap;
                let right_w = m.content_w - left_w - gap;
                draw_source_panel(fb, self, t, &m, m.pad, body_y, left_w, body_h);
                let out_h = (body_h - gap) * 0.60;
                draw_output_panel(fb, self, t, &m, right_x, body_y, right_w, out_h);
                draw_cheats(fb, self, t, &m, right_x, body_y + out_h + gap, right_w, body_h - out_h - gap);
            }
            Layout::Deck => {
                let deck_h = 56.0 * m.s;
                let body_h = m.content_h - deck_h - gap;
                let left_w = (m.content_w - gap) * 0.57;
                let right_x = m.pad + left_w + gap;
                let right_w = m.content_w - left_w - gap;
                draw_source_panel(fb, self, t, &m, m.pad, m.content_y, left_w, body_h);
                let out_h = (body_h - gap) * 0.60;
                draw_output_panel(fb, self, t, &m, right_x, m.content_y, right_w, out_h);
                draw_cheats(fb, self, t, &m, right_x, m.content_y + out_h + gap, right_w, body_h - out_h - gap);
                draw_deck(fb, self, t, &m, m.pad, m.content_y + body_h + gap, m.content_w, deck_h);
            }
        }
        draw_command(fb, self, t, &m);
        draw_status(fb, self, t, &m);
        if self.help_open {
            draw_help(fb, self, t, &m);
        }
    }
}

fn paint_key(c: char) -> Key {
    Key::Char(c)
}

pub fn parse_keys(s: &str) -> Vec<Key> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            if i + 1 >= chars.len() {
                break;
            }
            i += 1;
            match chars[i] {
                'n' | 'r' => out.push(Key::Enter),
                't' => out.push(Key::Tab),
                'b' => out.push(Key::Backspace),
                'e' => out.push(Key::Esc),
                '\\' => out.push(Key::Char('\\')),
                'u' => {
                    if i + 1 < chars.len() && chars[i + 1] == '{' {
                        let mut j = i + 2;
                        let mut hex = String::new();
                        while j < chars.len() && chars[j] != '}' {
                            hex.push(chars[j]);
                            j += 1;
                        }
                        if j < chars.len() && chars[j] == '}' {
                            if let Ok(n) = u32::from_str_radix(&hex, 16) {
                                if let Some(ch) = char::from_u32(n) {
                                    out.push(Key::Char(ch));
                                }
                            }
                            i = j;
                        }
                    } else if i + 4 < chars.len() {
                        let hex: String = chars[i + 1..i + 5].iter().collect();
                        if let Ok(n) = u32::from_str_radix(&hex, 16) {
                            if let Some(ch) = char::from_u32(n) {
                                out.push(Key::Char(ch));
                            }
                        }
                        i += 4;
                    }
                }
                other => out.push(Key::Char(other)),
            }
        } else if c == '\n' || c == '\r' {
            out.push(Key::Enter);
        } else {
            out.push(paint_key(c));
        }
        i += 1;
    }
    out
}

pub fn render(out: &str, width: usize, height: usize, example: Option<usize>, keys: &str, frontend_path: Option<&str>) -> Result<(), String> {
    let ui = crate::frontend::load(frontend_path)?;
    let mut b = Browser::new(ui);
    if let Some(n) = example {
        if n == 0 || n > b.examples.len() {
            return Err(format!("example index {} is out of range", n));
        }
        b.load_example(n - 1);
    }
    for k in parse_keys(keys) {
        if b.apply_key(k) {
            break;
        }
    }
    gfx::render_to_ppm(width, height, out, |fb| b.paint(fb)).map_err(|e| e.to_string())
}

pub fn launch(frontend_path: Option<&str>) -> i32 {
    let ui = match crate::frontend::load(frontend_path) {
        Ok(ui) => ui,
        Err(e) => {
            eprintln!("{}", e);
            return 2;
        }
    };
    let title = ui.title.clone();
    let browser = Rc::new(RefCell::new(Browser::new(ui)));
    let b_draw = browser.clone();
    let b_key = browser.clone();
    gfx::run_window(
        &title,
        1180,
        760,
        move |fb| {
            b_draw.borrow().paint(fb);
        },
        move |k| {
            if k == Key::Char('\u{11}') {
                return true;
            }
            b_key.borrow_mut().apply_key(k)
        },
    )
}
