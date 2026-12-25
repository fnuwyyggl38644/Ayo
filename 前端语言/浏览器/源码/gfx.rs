//! Self-drawing graphics engine for Ayo's browser.
//!
//! A `FrameBuffer` is a plain RGBA byte array rasterised with CoreGraphics
//! primitives and CoreText glyphs.  `run_window` puts that frame buffer into a
//! native AppKit NSWindow.  No web document, style sheet, scripting runtime,
//! embedded web control or browser engine is involved anywhere.  The same
//! primitives are used for off-screen frame export, so the window and
//! `render --out` are bit-identical.
//!
//! Only system frameworks are used: CoreFoundation, CoreGraphics, CoreText,
//! AppKit and the Objective-C runtime.  No Cargo, no crates.

#![allow(
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    unused_imports,
    unused_variables,
    unused_mut,
    static_mut_refs
)]

use std::cell::RefCell;
use std::ffi::{c_void, CStr, CString};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

// ---------------------------------------------------------------------------
// CoreGraphics / CoreText / CoreFoundation FFI
// ---------------------------------------------------------------------------

pub type Id = *mut c_void;
pub type CGFloat = f64;

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct CGPoint {
    pub x: CGFloat,
    pub y: CGFloat,
}
#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct CGSize {
    pub width: CGFloat,
    pub height: CGFloat,
}
#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}
#[repr(C)]
#[derive(Copy, Clone)]
struct CGAffineTransform {
    a: CGFloat,
    b: CGFloat,
    c: CGFloat,
    d: CGFloat,
    tx: CGFloat,
    ty: CGFloat,
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
    fn CFStringCreateWithCString(alloc: *const c_void, s: *const i8, enc: u32) -> Id;
    fn CFDictionaryCreate(
        alloc: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        num: usize,
        key_cb: *const c_void,
        value_cb: *const c_void,
    ) -> Id;
    fn CFAttributedStringCreate(alloc: *const c_void, s: Id, attrs: Id) -> Id;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    static kCFBooleanTrue: *const c_void;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> Id;
    fn CGColorSpaceRelease(s: Id);
    fn CGBitmapContextCreate(
        data: *mut c_void,
        w: usize,
        h: usize,
        bpc: usize,
        bpr: usize,
        space: Id,
        info: u32,
    ) -> Id;
    fn CGContextRelease(c: Id);
    fn CGContextSetRGBFillColor(c: Id, r: f64, g: f64, b: f64, a: f64);
    fn CGContextSetRGBStrokeColor(c: Id, r: f64, g: f64, b: f64, a: f64);
    fn CGContextSetLineWidth(c: Id, w: f64);
    fn CGContextSetLineCap(c: Id, cap: i32);
    fn CGContextSetLineJoin(c: Id, join: i32);
    fn CGContextFillRect(c: Id, r: CGRect);
    fn CGContextStrokeRect(c: Id, r: CGRect);
    fn CGContextSaveGState(c: Id);
    fn CGContextRestoreGState(c: Id);
    fn CGContextBeginPath(c: Id);
    fn CGContextClosePath(c: Id);
    fn CGContextMoveToPoint(c: Id, x: f64, y: f64);
    fn CGContextAddLineToPoint(c: Id, x: f64, y: f64);
    fn CGContextAddArcToPoint(c: Id, x1: f64, y1: f64, x2: f64, y2: f64, radius: f64);
    fn CGContextAddEllipseInRect(c: Id, r: CGRect);
    fn CGContextFillPath(c: Id);
    fn CGContextStrokePath(c: Id);
    fn CGContextClipToRect(c: Id, r: CGRect);
    fn CGContextTranslateCTM(c: Id, tx: f64, ty: f64);
    fn CGContextScaleCTM(c: Id, sx: f64, sy: f64);
    fn CGContextDrawImage(c: Id, r: CGRect, image: Id);
    fn CGContextSetInterpolationQuality(c: Id, q: i32);
    fn CGContextSetTextMatrix(c: Id, t: CGAffineTransform);
    fn CGContextSetTextPosition(c: Id, x: f64, y: f64);
    fn CGImageCreate(
        w: usize,
        h: usize,
        bpc: usize,
        bpp: usize,
        bpr: usize,
        space: Id,
        bitmap_info: u32,
        provider: Id,
        decode: *const c_void,
        should_interpolate: bool,
        intent: u32,
    ) -> Id;
    fn CGImageRelease(img: Id);
    fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const c_void,
        size: usize,
        release: *const c_void,
    ) -> Id;
    fn CGDataProviderRelease(p: Id);
}

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTFontCreateWithName(name: Id, size: f64, matrix: *const c_void) -> Id;
    fn CTLineCreateWithAttributedString(s: Id) -> Id;
    fn CTLineDraw(line: Id, ctx: Id);
    fn CTLineGetTypographicBounds(
        line: Id,
        asc: *mut f64,
        desc: *mut f64,
        lead: *mut f64,
    ) -> f64;
    static kCTFontAttributeName: *const c_void;
    static kCTForegroundColorFromContextAttributeName: *const c_void;
}

// ---------------------------------------------------------------------------
// Objective-C runtime + AppKit
// ---------------------------------------------------------------------------

type Sel = *mut c_void;

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const i8) -> Id;
    fn sel_registerName(name: *const i8) -> Sel;
    fn objc_msgSend();
    fn objc_allocateClassPair(superclass: Id, name: *const i8, extra: usize) -> Id;
    fn objc_registerClassPair(cls: Id);
    fn class_addMethod(cls: Id, sel: Sel, imp: *const c_void, types: *const i8) -> bool;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {
    // Merely referencing this block makes the linker load AppKit.
    fn NSApplicationMain(argc: i32, argv: *const *const i8) -> i32;
}

// ---------------------------------------------------------------------------
// Public colours, fonts and keys
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r, g, b, a }
    }
    pub const fn with_alpha(self, a: u8) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = t.max(0.0).min(1.0);
        let f = |a: u8, b: u8| -> u8 {
            let v = a as f32 + (b as f32 - a as f32) * t;
            v.round().max(0.0).min(255.0) as u8
        };
        Color::rgba(
            f(self.r, other.r),
            f(self.g, other.g),
            f(self.b, other.b),
            f(self.a, other.a),
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Font {
    Sans,
    SansBold,
    Display,
    DisplayBold,
    Mono,
    MonoBold,
}

impl Font {
    fn name(self) -> &'static str {
        match self {
            Font::Sans => "Helvetica Neue",
            Font::SansBold => "Helvetica Neue Bold",
            Font::Display => "Avenir Next",
            Font::DisplayBold => "Avenir Next Demi Bold",
            Font::Mono => "Menlo",
            Font::MonoBold => "Menlo Bold",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Backspace,
    Esc,
    Tab,
    Up,
    Down,
    Left,
    Right,
}

// ---------------------------------------------------------------------------
// FrameBuffer: a self-contained RGBA raster + CoreText text drawing
// ---------------------------------------------------------------------------

pub struct FrameBuffer {
    pub width: usize,
    pub height: usize,
    data: Vec<u8>,
    ctx: Id,
    space: Id,
    fonts: Vec<(&'static str, f64, Id)>,
}

impl FrameBuffer {
    pub fn new(width: usize, height: usize) -> FrameBuffer {
        let width = width.max(1);
        let height = height.max(1);
        let mut data = vec![255u8; width * height * 4];
        unsafe {
            let space = CGColorSpaceCreateDeviceRGB();
            let ctx = CGBitmapContextCreate(
                data.as_mut_ptr() as *mut c_void,
                width,
                height,
                8,
                width * 4,
                space,
                0x4001, // kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big
            );
            assert!(!ctx.is_null(), "CGBitmapContextCreate failed");
            FrameBuffer {
                width,
                height,
                data,
                ctx,
                space,
                fonts: Vec::new(),
            }
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }

    fn user_rect(&self, x: f32, y: f32, w: f32, h: f32) -> CGRect {
        CGRect {
            origin: CGPoint {
                x: x as f64,
                y: (self.height as f64) - (y as f64) - (h as f64),
            },
            size: CGSize {
                width: w as f64,
                height: h as f64,
            },
        }
    }

    fn set_fill(&self, c: Color) {
        unsafe {
            CGContextSetRGBFillColor(
                self.ctx,
                c.r as f64 / 255.0,
                c.g as f64 / 255.0,
                c.b as f64 / 255.0,
                c.a as f64 / 255.0,
            );
        }
    }

    fn set_stroke(&self, c: Color) {
        unsafe {
            CGContextSetRGBStrokeColor(
                self.ctx,
                c.r as f64 / 255.0,
                c.g as f64 / 255.0,
                c.b as f64 / 255.0,
                c.a as f64 / 255.0,
            );
        }
    }

    pub fn clear(&mut self, color: Color) {
        self.fill_rect(0.0, 0.0, self.width as f32, self.height as f32, color);
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        if w <= 0.0 || h <= 0.0 || color.a == 0 {
            return;
        }
        self.set_fill(color);
        unsafe {
            CGContextFillRect(self.ctx, self.user_rect(x, y, w, h));
        }
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, line_width: f32) {
        if w <= 0.0 || h <= 0.0 || line_width <= 0.0 || color.a == 0 {
            return;
        }
        self.set_stroke(color);
        unsafe {
            CGContextSetLineWidth(self.ctx, line_width as f64);
            CGContextStrokeRect(self.ctx, self.user_rect(x, y, w, h));
        }
    }

    pub fn fill_rect_alpha(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let mut c = color;
        if c.a == 255 {
            c.a = 128;
        }
        self.fill_rect(x, y, w, h, c);
    }

    /// A soft drop shadow drawn as stacked translucent rounded rectangles.
    pub fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, spread: f32, alpha: u8) {
        let mut i = 0;
        while i < 6 {
            let t = i as f32 / 6.0;
            let grow = t * spread;
            let a = ((alpha as f32) * (1.0 - t)).max(0.0) as u8;
            self.fill_rounded(
                x - grow,
                y - grow + spread * 0.45,
                w + grow * 2.0,
                h + grow * 2.0,
                radius + grow,
                Color::rgba(0, 0, 0, a),
            );
            i += 1;
        }
    }

    fn rounded_path(&self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
        let x0 = x as f64;
        let y0 = self.height as f64 - (y + h) as f64;
        let x1 = (x + w) as f64;
        let y1 = self.height as f64 - y as f64;
        unsafe {
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, x0 + r as f64, y0);
            CGContextAddLineToPoint(self.ctx, x1 - r as f64, y0);
            CGContextAddArcToPoint(self.ctx, x1, y0, x1, y0 + r as f64, r as f64);
            CGContextAddLineToPoint(self.ctx, x1, y1 - r as f64);
            CGContextAddArcToPoint(self.ctx, x1, y1, x1 - r as f64, y1, r as f64);
            CGContextAddLineToPoint(self.ctx, x0 + r as f64, y1);
            CGContextAddArcToPoint(self.ctx, x0, y1, x0, y1 - r as f64, r as f64);
            CGContextAddLineToPoint(self.ctx, x0, y0 + r as f64);
            CGContextAddArcToPoint(self.ctx, x0, y0, x0 + r as f64, y0, r as f64);
            CGContextClosePath(self.ctx);
        }
    }

    pub fn fill_rounded(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        if w <= 0.0 || h <= 0.0 || color.a == 0 {
            return;
        }
        self.set_fill(color);
        self.rounded_path(x, y, w, h, radius);
        unsafe {
            CGContextFillPath(self.ctx);
        }
    }

    pub fn stroke_rounded(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: Color,
        line_width: f32,
    ) {
        if w <= 0.0 || h <= 0.0 || color.a == 0 || line_width <= 0.0 {
            return;
        }
        self.set_stroke(color);
        unsafe {
            CGContextSetLineWidth(self.ctx, line_width as f64);
            CGContextSetLineCap(self.ctx, 1);
            CGContextSetLineJoin(self.ctx, 1);
        }
        self.rounded_path(x, y, w, h, radius);
        unsafe {
            CGContextStrokePath(self.ctx);
        }
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Color) {
        if width <= 0.0 || color.a == 0 {
            return;
        }
        self.set_stroke(color);
        unsafe {
            CGContextSetLineWidth(self.ctx, width as f64);
            CGContextSetLineCap(self.ctx, 1);
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, x1 as f64, self.height as f64 - y1 as f64);
            CGContextAddLineToPoint(self.ctx, x2 as f64, self.height as f64 - y2 as f64);
            CGContextStrokePath(self.ctx);
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, color: Color) {
        if r <= 0.0 || color.a == 0 {
            return;
        }
        self.set_fill(color);
        unsafe {
            CGContextBeginPath(self.ctx);
            CGContextAddEllipseInRect(self.ctx, self.user_rect(cx - r, cy - r, r * 2.0, r * 2.0));
            CGContextFillPath(self.ctx);
        }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, color: Color, width: f32) {
        if r <= 0.0 || color.a == 0 || width <= 0.0 {
            return;
        }
        self.set_stroke(color);
        unsafe {
            CGContextSetLineWidth(self.ctx, width as f64);
            CGContextBeginPath(self.ctx);
            CGContextAddEllipseInRect(self.ctx, self.user_rect(cx - r, cy - r, r * 2.0, r * 2.0));
            CGContextStrokePath(self.ctx);
        }
    }

    pub fn fill_arc_ring(&mut self, cx: f32, cy: f32, inner: f32, outer: f32, start_deg: f32, sweep_deg: f32, color: Color) {
        if color.a == 0 || outer <= inner {
            return;
        }
        // Self-rasterised ring segment: sample small quads along the arc.
        let steps = ((sweep_deg.abs() / 3.0).ceil() as usize).max(1);
        let mut i = 0;
        while i < steps {
            let a0 = (start_deg + sweep_deg * i as f32 / steps as f32).to_radians();
            let a1 = (start_deg + sweep_deg * (i + 1) as f32 / steps as f32).to_radians();
            let p = |a: f32, r: f32| (cx + a.cos() * r, cy + a.sin() * r);
            let (x0, y0) = p(a0, inner);
            let (x1, y1) = p(a0, outer);
            let (x2, y2) = p(a1, outer);
            let (x3, y3) = p(a1, inner);
            self.fill_quad(x0, y0, x1, y1, x2, y2, x3, y3, color);
            i += 1;
        }
    }

    fn fill_quad(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32, color: Color) {
        self.set_fill(color);
        unsafe {
            CGContextBeginPath(self.ctx);
            CGContextMoveToPoint(self.ctx, x0 as f64, self.height as f64 - y0 as f64);
            CGContextAddLineToPoint(self.ctx, x1 as f64, self.height as f64 - y1 as f64);
            CGContextAddLineToPoint(self.ctx, x2 as f64, self.height as f64 - y2 as f64);
            CGContextAddLineToPoint(self.ctx, x3 as f64, self.height as f64 - y3 as f64);
            CGContextClosePath(self.ctx);
            CGContextFillPath(self.ctx);
        }
    }

    /// Linear gradient implemented by drawing interpolated bands ourselves.
    pub fn gradient_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c1: Color, c2: Color, vertical: bool) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        if vertical {
            let n = h.floor().max(1.0) as usize;
            let mut i = 0;
            while i < n {
                let t = i as f32 / (n as f32 - 1.0).max(1.0);
                self.fill_rect(x, y + i as f32, w, 1.0, c1.mix(c2, t));
                i += 1;
            }
        } else {
            let n = w.floor().max(1.0) as usize;
            let mut i = 0;
            while i < n {
                let t = i as f32 / (n as f32 - 1.0).max(1.0);
                self.fill_rect(x + i as f32, y, 1.0, h, c1.mix(c2, t));
                i += 1;
            }
        }
    }

    fn intern_font(&mut self, name: &'static str, size: f32) -> Id {
        if let Some((_, _, f)) = self.fonts.iter().find(|(n, s, _)| *n == name && (*s - size as f64).abs() < 0.01) {
            return *f;
        }
        let f = make_font(name, size as f64);
        self.fonts.push((name, size as f64, f));
        f
    }

    /// Draw one line of text.  `(x, y)` is the top-left of the line box.
    /// Returns the advance width.  Glyph shaping/fallback is done by CoreText.
    pub fn text(&mut self, x: f32, y: f32, s: &str, size: f32, color: Color, font: Font) -> f32 {
        if s.is_empty() || color.a == 0 {
            return 0.0;
        }
        let fontref = self.intern_font(font.name(), size);
        unsafe {
            let txt = cfstr(s);
            let keys = [
                kCTFontAttributeName,
                kCTForegroundColorFromContextAttributeName,
            ];
            let vals = [fontref as *const c_void, kCFBooleanTrue];
            let attrs = CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                vals.as_ptr(),
                2,
                &kCFTypeDictionaryKeyCallBacks as *const _ as *const c_void,
                &kCFTypeDictionaryValueCallBacks as *const _ as *const c_void,
            );
            let attributed = CFAttributedStringCreate(std::ptr::null(), txt, attrs);
            let line = CTLineCreateWithAttributedString(attributed);
            let mut asc = 0.0f64;
            let mut desc = 0.0f64;
            let mut lead = 0.0f64;
            let width = CTLineGetTypographicBounds(line, &mut asc, &mut desc, &mut lead);
            self.set_fill(color);
            CGContextSetTextMatrix(
                self.ctx,
                CGAffineTransform {
                    a: 1.0,
                    b: 0.0,
                    c: 0.0,
                    d: 1.0,
                    tx: 0.0,
                    ty: 0.0,
                },
            );
            let baseline = self.height as f64 - (y as f64) - asc;
            CGContextSetTextPosition(self.ctx, x as f64, baseline);
            CTLineDraw(line, self.ctx);
            CFRelease(line as *const c_void);
            CFRelease(attributed as *const c_void);
            CFRelease(attrs as *const c_void);
            CFRelease(txt as *const c_void);
            width as f32
        }
    }

    pub fn text_clipped(
        &mut self,
        x: f32,
        y: f32,
        s: &str,
        size: f32,
        color: Color,
        font: Font,
        max_width: f32,
    ) -> f32 {
        if max_width <= 0.0 {
            return 0.0;
        }
        let measured = measure(s, size, font);
        if measured <= max_width {
            return self.text(x, y, s, size, color, font);
        }
        let ell = "…";
        let ell_w = measure(ell, size, font);
        let mut cut = s.to_string();
        while !cut.is_empty() && measure(&cut, size, font) + ell_w > max_width {
            cut.pop();
        }
        let clipped = format!("{}{}", cut, ell);
        self.text(x, y, &clipped, size, color, font)
    }

    pub fn text_right(&mut self, right_x: f32, y: f32, s: &str, size: f32, color: Color, font: Font) -> f32 {
        let w = measure(s, size, font);
        self.text(right_x - w, y, s, size, color, font);
        w
    }

    pub fn text_clipped_right(
        &mut self,
        right_x: f32,
        y: f32,
        s: &str,
        size: f32,
        color: Color,
        font: Font,
        max_width: f32,
    ) -> f32 {
        let measured = measure(s, size, font);
        if measured <= max_width {
            return self.text_right(right_x, y, s, size, color, font);
        }
        let ell = "…";
        let ell_w = measure(ell, size, font);
        let mut cut = s.to_string();
        while !cut.is_empty() && measure(&cut, size, font) + ell_w > max_width {
            cut.pop();
        }
        let clipped = format!("{}{}", cut, ell);
        self.text_right(right_x, y, &clipped, size, color, font)
    }

    /// Draw a small triangle/chevron-like mark used by the browser chrome.
    pub fn mark(&mut self, x: f32, y: f32, size: f32, color: Color, kind: u8) {
        match kind {
            0 => {
                // diamond
                self.set_fill(color);
                unsafe {
                    CGContextBeginPath(self.ctx);
                    CGContextMoveToPoint(self.ctx, x as f64, self.height as f64 - (y + size / 2.0) as f64);
                    CGContextAddLineToPoint(self.ctx, (x + size / 2.0) as f64, self.height as f64 - y as f64);
                    CGContextAddLineToPoint(self.ctx, (x + size) as f64, self.height as f64 - (y + size / 2.0) as f64);
                    CGContextAddLineToPoint(self.ctx, (x + size / 2.0) as f64, self.height as f64 - (y + size) as f64);
                    CGContextClosePath(self.ctx);
                    CGContextFillPath(self.ctx);
                }
            }
            1 => {
                // horizontal bars
                self.fill_rect(x, y, size, size * 0.16, color);
                self.fill_rect(x, y + size * 0.42, size, size * 0.16, color);
                self.fill_rect(x, y + size * 0.84, size, size * 0.16, color);
            }
            _ => {
                // circle with hole
                self.fill_circle(x + size / 2.0, y + size / 2.0, size / 2.0, color);
                self.fill_circle(x + size / 2.0, y + size / 2.0, size * 0.22, Color::rgb(0, 0, 0));
            }
        }
    }

    pub fn write_ppm<P: AsRef<Path>>(&self, path: P) -> std::io::Result<()> {
        self.save_ppm(path)
    }

    pub fn save_ppm<P: AsRef<Path>>(&self, path: P) -> std::io::Result<()> {
        let file = File::create(path)?;
        let mut out = BufWriter::new(file);
        write!(out, "P6\n{} {}\n255\n", self.width, self.height)?;
        for row in 0..self.height {
            let mut line = Vec::with_capacity(self.width * 3);
            let start = row * self.width * 4;
            for x in 0..self.width {
                let i = start + x * 4;
                line.push(self.data[i]);
                line.push(self.data[i + 1]);
                line.push(self.data[i + 2]);
            }
            out.write_all(&line)?;
        }
        out.flush()
    }

    pub fn rgb_snapshot(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.width * self.height * 3);
        for row in 0..self.height {
            let start = row * self.width * 4;
            for x in 0..self.width {
                let i = start + x * 4;
                out.push(self.data[i]);
                out.push(self.data[i + 1]);
                out.push(self.data[i + 2]);
            }
        }
        out
    }

    fn make_cgimage(&self) -> (Id, Id) {
        unsafe {
            let provider = CGDataProviderCreateWithData(
                std::ptr::null_mut(),
                self.data.as_ptr() as *const c_void,
                self.data.len(),
                std::ptr::null(),
            );
            let img = CGImageCreate(
                self.width,
                self.height,
                8,
                32,
                self.width * 4,
                self.space,
                0x4001,
                provider,
                std::ptr::null(),
                false,
                0,
            );
            (img, provider)
        }
    }
}

impl Drop for FrameBuffer {
    fn drop(&mut self) {
        unsafe {
            for (_, _, f) in self.fonts.drain(..) {
                CFRelease(f as *const c_void);
            }
            CGContextRelease(self.ctx);
            CGColorSpaceRelease(self.space);
        }
    }
}

fn cfstr(s: &str) -> Id {
    let c = CString::new(s).unwrap_or_else(|_| CString::new("").unwrap());
    unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), 0x08000100) }
}

fn make_font(name: &str, size: f64) -> Id {
    unsafe {
        let cf = cfstr(name);
        let f = CTFontCreateWithName(cf, size, std::ptr::null());
        CFRelease(cf as *const c_void);
        f
    }
}

pub fn measure(s: &str, size: f32, font: Font) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    unsafe {
        let fontref = make_font(font.name(), size as f64);
        let txt = cfstr(s);
        let keys = [
            kCTFontAttributeName,
            kCTForegroundColorFromContextAttributeName,
        ];
        let vals = [fontref as *const c_void, kCFBooleanTrue];
        let attrs = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            vals.as_ptr(),
            2,
            &kCFTypeDictionaryKeyCallBacks as *const _ as *const c_void,
            &kCFTypeDictionaryValueCallBacks as *const _ as *const c_void,
        );
        let attributed = CFAttributedStringCreate(std::ptr::null(), txt, attrs);
        let line = CTLineCreateWithAttributedString(attributed);
        let mut asc = 0.0;
        let mut desc = 0.0;
        let mut lead = 0.0;
        let width = CTLineGetTypographicBounds(line, &mut asc, &mut desc, &mut lead);
        CFRelease(line as *const c_void);
        CFRelease(attributed as *const c_void);
        CFRelease(attrs as *const c_void);
        CFRelease(txt as *const c_void);
        CFRelease(fontref as *const c_void);
        width as f32
    }
}

/// Greedy word-wrap for UI prose.  Never returns an empty vector for non-empty
/// input.  Very long words are hard-split by characters.
pub fn wrap_text(s: &str, size: f32, font: Font, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in s.split('\n') {
        if raw.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in raw.split(' ') {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{} {}", current, word)
            };
            if measure(&candidate, size, font) <= max_width {
                current = candidate;
            } else {
                if !current.is_empty() {
                    lines.push(current);
                }
                if measure(word, size, font) <= max_width {
                    current = word.to_string();
                } else {
                    let mut piece = String::new();
                    for ch in word.chars() {
                        let test = format!("{}{}", piece, ch);
                        if measure(&test, size, font) > max_width && !piece.is_empty() {
                            lines.push(piece);
                            piece = String::new();
                        }
                        piece.push(ch);
                    }
                    current = piece;
                }
            }
        }
        if !current.is_empty() || raw.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

// ---------------------------------------------------------------------------
// Objective-C message helpers
// ---------------------------------------------------------------------------

unsafe fn sel(name: &str) -> Sel {
    let c = CString::new(name).unwrap();
    sel_registerName(c.as_ptr())
}

unsafe fn cls(name: &str) -> Id {
    let c = CString::new(name).unwrap();
    objc_getClass(c.as_ptr())
}

unsafe fn nsstring(s: &str) -> Id {
    let c = CString::new(s).unwrap_or_else(|_| CString::new("").unwrap());
    let f: extern "C" fn(Id, Sel, *const i8) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    f(cls("NSString"), sel("stringWithUTF8String:"), c.as_ptr())
}

unsafe fn msg0(obj: Id, name: &str) -> Id {
    let f: extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name))
}

unsafe fn msg_id(obj: Id, name: &str, a: Id) -> Id {
    let f: extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a)
}

unsafe fn msg_ptr(obj: Id, name: &str, a: *const c_void) -> Id {
    let f: extern "C" fn(Id, Sel, *const c_void) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a)
}

unsafe fn msg_void(obj: Id, name: &str) {
    let f: extern "C" fn(Id, Sel) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name));
}

unsafe fn msg_void_id(obj: Id, name: &str, a: Id) {
    let f: extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), a);
}

unsafe fn msg_void_bool(obj: Id, name: &str, v: bool) {
    let f: extern "C" fn(Id, Sel, i8) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), if v { 1 } else { 0 });
}

unsafe fn msg_void_rect(obj: Id, name: &str, rect: CGRect) {
    let f: extern "C" fn(Id, Sel, CGRect) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), rect);
}

unsafe fn msg_bool(obj: Id, name: &str) -> bool {
    let f: extern "C" fn(Id, Sel) -> i8 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name)) != 0
}

unsafe fn msg_u16(obj: Id, name: &str) -> u16 {
    let f: extern "C" fn(Id, Sel) -> u16 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name))
}

unsafe fn msg_u64(obj: Id, name: &str) -> u64 {
    let f: extern "C" fn(Id, Sel) -> u64 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name))
}

unsafe fn msg_rect(obj: Id, name: &str, rect: CGRect) -> Id {
    let f: extern "C" fn(Id, Sel, CGRect) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), rect)
}

unsafe fn msg_id_window_init(obj: Id, name: &str, rect: CGRect, style: u64, backing: u64, defer: bool) -> Id {
    let f: extern "C" fn(Id, Sel, CGRect, u64, u64, i8) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), rect, style, backing, if defer { 1 } else { 0 })
}

unsafe fn msg_bool_set_policy(obj: Id, name: &str, v: i64) -> bool {
    let f: extern "C" fn(Id, Sel, i64) -> i8 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), v) != 0
}

unsafe fn msg_void_usize(obj: Id, name: &str, v: usize) {
    let f: extern "C" fn(Id, Sel, usize) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(name), v);
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> CGRect {
    CGRect {
        origin: CGPoint {
            x: x as f64,
            y: y as f64,
        },
        size: CGSize {
            width: w as f64,
            height: h as f64,
        },
    }
}

// ---------------------------------------------------------------------------
// Portable render-only entry point
// ---------------------------------------------------------------------------

pub fn render_to_ppm<P: AsRef<Path>>(
    width: usize,
    height: usize,
    path: P,
    mut paint: impl FnMut(&mut FrameBuffer),
) -> std::io::Result<()> {
    let mut fb = FrameBuffer::new(width, height);
    paint(&mut fb);
    fb.save_ppm(path)
}

// ---------------------------------------------------------------------------
// Native window: NSView subclass + event loop
// ---------------------------------------------------------------------------

struct AppState {
    fb: FrameBuffer,
    paint: Box<dyn FnMut(&mut FrameBuffer)>,
    on_key: Option<Box<dyn FnMut(Key) -> bool>>,
    view: Id,
}

thread_local! {
    static APP: RefCell<Option<Box<AppState>>> = RefCell::new(None);
}

extern "C" fn view_draw_rect(_this: Id, _sel: Sel, _dirty: CGRect) {
    APP.with(|cell| {
        let mut borrowed = cell.borrow_mut();
        if let Some(st) = borrowed.as_mut() {
            (st.paint)(&mut st.fb);
            unsafe {
                let nctx_class = cls("NSGraphicsContext");
                let nctx = msg0(nctx_class, "currentContext");
                if nctx.is_null() {
                    return;
                }
                let cg = msg0(nctx, "CGContext");
                if cg.is_null() {
                    return;
                }
                let view = st.view;
                let bounds: CGRect = {
                    let f: extern "C" fn(Id, Sel) -> CGRect =
                        std::mem::transmute(objc_msgSend as *const ());
                    f(view, sel("bounds"))
                };
                let (img, provider) = st.fb.make_cgimage();
                if !img.is_null() {
                    CGContextSetInterpolationQuality(cg, 2);
                    CGContextDrawImage(cg, bounds, img);
                    CGImageRelease(img);
                }
                if !provider.is_null() {
                    CGDataProviderRelease(provider);
                }
            }
        }
    });
}

extern "C" fn view_key_down(_this: Id, _sel: Sel, event: Id) {
    let mut should_quit = false;
    unsafe {
        let code = msg_u16(event, "keyCode");
        let flags = msg_u64(event, "modifierFlags");
        let cmd_or_ctrl = flags & ((1 << 18) | (1 << 20)) != 0;
        if cmd_or_ctrl && code == 12 {
            terminate_app();
            return;
        }
        let mut keys: Vec<Key> = Vec::new();
        match code {
            36 | 76 => keys.push(Key::Enter),
            51 | 117 => keys.push(Key::Backspace),
            53 => keys.push(Key::Esc),
            48 => keys.push(Key::Tab),
            123 => keys.push(Key::Left),
            124 => keys.push(Key::Right),
            125 => keys.push(Key::Down),
            126 => keys.push(Key::Up),
            _ => {
                if !cmd_or_ctrl {
                    let chars = msg0(event, "characters");
                    if !chars.is_null() {
                        let ptr = msg0(chars, "UTF8String") as *const i8;
                        if !ptr.is_null() {
                            let s = CStr::from_ptr(ptr).to_string_lossy();
                            for ch in s.chars() {
                                if ch == '\u{7f}' || ch == '\r' || ch == '\n' {
                                    continue;
                                }
                                if ch.is_control() {
                                    continue;
                                }
                                keys.push(Key::Char(ch));
                            }
                        }
                    }
                }
            }
        }
        for k in keys {
            APP.with(|cell| {
                let mut borrowed = cell.borrow_mut();
                if let Some(st) = borrowed.as_mut() {
                    if let Some(mut f) = st.on_key.take() {
                        let quit = f(k);
                        st.on_key = Some(f);
                        if quit {
                            should_quit = true;
                        }
                    }
                    let view = st.view;
                    msg_void_bool(view, "setNeedsDisplay:", true);
                }
            });
            if should_quit {
                terminate_app();
                return;
            }
        }
    }
}

extern "C" fn view_accepts_first_responder(_this: Id, _sel: Sel) -> i8 {
    1
}

extern "C" fn window_will_close(_this: Id, _sel: Sel, _notification: Id) {
    unsafe { terminate_app(); }
}

unsafe fn ensure_view_class() -> Id {
    let existing = cls("DshLangRasterView");
    if !existing.is_null() {
        return existing;
    }
    let superclass = cls("NSView");
    let name = CString::new("DshLangRasterView").unwrap();
    let c = objc_allocateClassPair(superclass, name.as_ptr(), 0);
    let enc_draw = b"v@:{CGRect={CGPoint=dd}{CGSize=dd}}\0";
    let enc_void_obj = b"v@:@\0";
    let enc_bool = b"B@:\0";
    class_addMethod(
        c,
        sel("drawRect:"),
        view_draw_rect as *const c_void,
        enc_draw.as_ptr() as *const i8,
    );
    class_addMethod(
        c,
        sel("keyDown:"),
        view_key_down as *const c_void,
        enc_void_obj.as_ptr() as *const i8,
    );
    class_addMethod(
        c,
        sel("acceptsFirstResponder"),
        view_accepts_first_responder as *const c_void,
        enc_bool.as_ptr() as *const i8,
    );
    objc_registerClassPair(c);
    c
}

unsafe fn ensure_delegate_class() -> Id {
    let existing = cls("DshLangWindowDelegate");
    if !existing.is_null() {
        return existing;
    }
    let superclass = cls("NSObject");
    let name = CString::new("DshLangWindowDelegate").unwrap();
    let c = objc_allocateClassPair(superclass, name.as_ptr(), 0);
    let enc = b"v@:@\0";
    class_addMethod(
        c,
        sel("windowWillClose:"),
        window_will_close as *const c_void,
        enc.as_ptr() as *const i8,
    );
    objc_registerClassPair(c);
    c
}

unsafe fn terminate_app() {
    let app = msg0(cls("NSApplication"), "sharedApplication");
    if !app.is_null() {
        msg_void_id(app, "terminate:", std::ptr::null_mut());
    }
}

/// Open a native window and run the AppKit event loop.  `paint` repaints the
/// frame buffer; `on_key` returns `true` to close the application.
pub fn run_window(
    title: &str,
    width: usize,
    height: usize,
    paint: impl FnMut(&mut FrameBuffer) + 'static,
    on_key: impl FnMut(Key) -> bool + 'static,
) -> i32 {
    unsafe {
        let app = msg0(cls("NSApplication"), "sharedApplication");
        let _ = msg_bool_set_policy(app, "setActivationPolicy:", 0);
        msg_void(app, "finishLaunching");

        let view_cls = ensure_view_class();
        let view_alloc = msg0(view_cls, "alloc");
        let view = msg_rect(view_alloc, "initWithFrame:", rect(0.0, 0.0, width as f32, height as f32));

        let win_cls = cls("NSWindow");
        let win_alloc = msg0(win_cls, "alloc");
        // titled | closable | miniaturizable | resizable
        let style: u64 = 1 | 2 | 4 | 8;
        let win = msg_id_window_init(win_alloc, "initWithContentRect:styleMask:backing:defer:", rect(0.0, 0.0, width as f32, height as f32), style, 2, false);
        msg_void_id(win, "setTitle:", nsstring(title));
        msg_void_bool(win, "setReleasedWhenClosed:", false);
        msg_void_id(win, "setContentView:", view);

        let delegate_cls = ensure_delegate_class();
        let delegate = msg0(msg0(delegate_cls, "alloc"), "init");
        msg_void_id(win, "setDelegate:", delegate);

        APP.with(|cell| {
            *cell.borrow_mut() = Some(Box::new(AppState {
                fb: FrameBuffer::new(width, height),
                paint: Box::new(paint),
                on_key: Some(Box::new(on_key)),
                view,
            }));
        });

        msg_void(win, "center");
        msg_void_id(win, "makeKeyAndOrderFront:", std::ptr::null_mut());
        msg_void_id(win, "makeFirstResponder:", view);
        msg_void_bool(app, "activateIgnoringOtherApps:", true);
        msg_void(app, "run");

        APP.with(|cell| {
            *cell.borrow_mut() = None;
        });
        let _ = NSApplicationMain;
    }
    0
}
