// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The few GDI+ functions needed to measure and draw text.

use crate::win::wide;
use std::ffi::c_void;
use std::ptr::null_mut;

type Object = *mut c_void;

#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const [u64; 3], out: *mut c_void) -> i32;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, format: i32, bits: *mut u32, out: *mut Object) -> i32;
    fn GdipDisposeImage(o: Object) -> i32;
    fn GdipGetImageGraphicsContext(image: Object, out: *mut Object) -> i32;
    fn GdipDeleteGraphics(o: Object) -> i32;
    fn GdipFlush(g: Object, how: i32) -> i32;
    fn GdipSetSmoothingMode(g: Object, mode: i32) -> i32;
    fn GdipSetTextRenderingHint(g: Object, mode: i32) -> i32;
    fn GdipNewPrivateFontCollection(out: *mut Object) -> i32;
    fn GdipPrivateAddMemoryFont(list: Object, data: *const u8, n: i32) -> i32;
    fn GdipGetFontCollectionFamilyList(list: Object, n: i32, out: *mut Object, found: *mut i32) -> i32;
    fn GdipCreateFontFamilyFromName(name: *const u16, list: Object, out: *mut Object) -> i32;
    fn GdipCreateFont(family: Object, size: f32, style: i32, unit: i32, out: *mut Object) -> i32;
    fn GdipDeleteFont(o: Object) -> i32;
    fn GdipStringFormatGetGenericTypographic(out: *mut Object) -> i32;
    fn GdipCloneStringFormat(from: Object, out: *mut Object) -> i32;
    fn GdipSetStringFormatFlags(o: Object, flags: i32) -> i32;
    fn GdipMeasureString(g: Object, s: *const u16, n: i32, font: Object, area: *const [f32; 4], format: Object, bounds: *mut [f32; 4], fitted: *mut i32, lines: *mut i32) -> i32;
    fn GdipCreateSolidFill(argb: u32, out: *mut Object) -> i32;
    fn GdipDeleteBrush(o: Object) -> i32;
    fn GdipCreatePen1(argb: u32, width: f32, unit: i32, out: *mut Object) -> i32;
    fn GdipSetPenLineJoin(o: Object, join: i32) -> i32;
    fn GdipDeletePen(o: Object) -> i32;
    fn GdipCreatePath(mode: i32, out: *mut Object) -> i32;
    fn GdipDeletePath(o: Object) -> i32;
    fn GdipAddPathString(path: Object, s: *const u16, n: i32, family: Object, style: i32, size: f32, area: *const [f32; 4], format: Object) -> i32;
    fn GdipDrawPath(g: Object, pen: Object, path: Object) -> i32;
    fn GdipFillPath(g: Object, brush: Object, path: Object) -> i32;
}

const PREMULTIPLIED: i32 = 0x000E200B;

/// What is needed to measure and draw text. Lives as long as the program.
pub struct Fonts {
    family: Object,
    plain: Object,
    /// Like `plain`, but counts spaces at the end.
    spaces: Object,
    ruler: Object,
}

impl Fonts {
    /// Uses the given font file, Georgia if Windows does not take it.
    pub fn load(file: &'static [u8]) -> Fonts {
        let mut f = Fonts { family: null_mut(), plain: null_mut(), spaces: null_mut(), ruler: null_mut() };
        let (mut token, mut list, mut image, mut found) = (0, null_mut(), null_mut(), 0);
        // SAFETY: every call gets places to write to; the font data is part of the program
        unsafe {
            GdiplusStartup(&mut token, &[1, 0, 0], null_mut());
            GdipNewPrivateFontCollection(&mut list);
            let ok = GdipPrivateAddMemoryFont(list, file.as_ptr(), file.len() as i32) == 0
                && GdipGetFontCollectionFamilyList(list, 1, &mut f.family, &mut found) == 0
                && found == 1;
            if !ok {
                GdipCreateFontFamilyFromName(wide("Georgia").as_ptr(), null_mut(), &mut f.family);
            }
            GdipStringFormatGetGenericTypographic(&mut f.plain);
            GdipCloneStringFormat(f.plain, &mut f.spaces);
            GdipSetStringFormatFlags(f.spaces, 0x6804);
            GdipCreateBitmapFromScan0(1, 1, 0, PREMULTIPLIED, null_mut(), &mut image);
            GdipGetImageGraphicsContext(image, &mut f.ruler);
            GdipSetTextRenderingHint(f.ruler, 4);
        }
        f
    }

    /// Width of a text in pixels.
    pub fn width(&self, s: &str, size: f64) -> f64 {
        let (s, mut font, mut out) = (wide(s), null_mut(), [0f32; 4]);
        // SAFETY: the text is zero-terminated, the font is deleted again
        unsafe {
            if s.len() == 1 || GdipCreateFont(self.family, size as f32, 0, 2, &mut font) != 0 {
                return 0.0;
            }
            GdipMeasureString(self.ruler, s.as_ptr(), -1, font, &[0.0; 4], self.spaces, &mut out, null_mut(), null_mut());
            GdipDeleteFont(font);
        }
        f64::from(out[2])
    }
}

/// Draws text with a soft shadow onto pixels with premultiplied alpha.
pub struct Painter<'a> {
    fonts: &'a Fonts,
    image: Object,
    g: Object,
    _pixels: &'a mut [u32],
}

impl<'a> Painter<'a> {
    pub fn new(fonts: &'a Fonts, pixels: &'a mut [u32], w: usize) -> Option<Painter<'a>> {
        let h = pixels.len() / w;
        let (mut image, mut g) = (null_mut(), null_mut());
        // SAFETY: the picture is w * h pixels and stays borrowed until the painter is dropped
        unsafe {
            if GdipCreateBitmapFromScan0(w as i32, h as i32, w as i32 * 4, PREMULTIPLIED, pixels.as_mut_ptr(), &mut image) != 0 {
                return None;
            }
            if GdipGetImageGraphicsContext(image, &mut g) != 0 {
                GdipDisposeImage(image);
                return None;
            }
            GdipSetSmoothingMode(g, 4);
        }
        Some(Painter { fonts, image, g, _pixels: pixels })
    }

    /// `k`: scale of the overlay, for the width of the shadow.
    pub fn text(&mut self, s: &str, x: f64, y: f64, size: f64, color: u32, k: f64) {
        let s = wide(s);
        let (mut path, mut brush) = (null_mut(), null_mut());
        // SAFETY: the text is zero-terminated, everything created here is deleted here
        unsafe {
            if GdipCreatePath(0, &mut path) != 0 {
                return;
            }
            let area = [x as f32, y as f32, 0.0, 0.0];
            GdipAddPathString(path, s.as_ptr(), -1, self.fonts.family, 0, size as f32, &area, self.fonts.plain);
            let shadow = ((color >> 24) * 34 / 255) << 24;
            for i in [3.0, 2.0, 1.0] {
                let mut pen = null_mut();
                if GdipCreatePen1(shadow, (i * 1.6 * k) as f32, 0, &mut pen) == 0 {
                    GdipSetPenLineJoin(pen, 2);
                    GdipDrawPath(self.g, pen, path);
                    GdipDeletePen(pen);
                }
            }
            if GdipCreateSolidFill(color, &mut brush) == 0 {
                GdipFillPath(self.g, brush, path);
                GdipDeleteBrush(brush);
            }
            GdipDeletePath(path);
        }
    }
}

impl Drop for Painter<'_> {
    fn drop(&mut self) {
        // SAFETY: both were created in `new`
        unsafe {
            GdipFlush(self.g, 1);
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.image);
        }
    }
}
