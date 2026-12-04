#[scarf::bridge]
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub mod cosmictext {
    use std::collections::HashMap;
    use std::sync::{Mutex, PoisonError};

    use cosmic_text as ct;
    use scarf::OwnedBytes;

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Metrics {
        pub font_size: f32,
        pub line_height: f32,
    }

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct LayoutSize {
        pub width: f32,
        pub height: f32,
        pub line_count: usize,
    }

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Color {
        pub r: u8,
        pub g: u8,
        pub b: u8,
        pub a: u8,
    }

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct CursorHit {
        pub line: usize,
        pub index: usize,
    }

    #[scarf(pod)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct LineLayout {
        pub line_index: usize,
        pub line_y: f32,
        pub line_top: f32,
        pub line_height: f32,
        pub width: f32,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Wrap {
        None,
        Glyph,
        Word,
        WordOrGlyph,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Align {
        Left,
        Right,
        Center,
        Justified,
        End,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Weight {
        Thin,
        ExtraLight,
        Light,
        Normal,
        Medium,
        SemiBold,
        Bold,
        ExtraBold,
        Black,
    }

    #[scarf(export)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Style {
        Normal,
        Italic,
        Oblique,
    }

    #[scarf(export)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum CosmicError {
        InvalidDimensions { width: u32, height: u32 },
        BufferTooSmall { need: usize, got: usize },
        Font(String),
    }

    #[scarf(record)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Attrs {
        pub family: Option<String>,
        pub weight: Weight,
        pub style: Style,
        pub monospace: bool,
    }

    #[scarf(record)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct RichSpan {
        pub text: String,
        pub attrs: Attrs,
        pub color: Option<Color>,
    }

    #[scarf(record)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct PositionedGlyph {
        pub line_index: usize,
        pub x: f32,
        pub y: f32,
        pub w: f32,
        pub start: usize,
        pub end: usize,
    }

    #[scarf(record)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct GlyphBitmap {
        pub width: u32,
        pub height: u32,
        pub left: i32,
        pub top: i32,
        pub is_color: bool,
        pub data: Vec<u8>,
    }

    #[scarf(record)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct ShapedGlyph {
        pub line_index: usize,
        pub line_y: f32,
        pub x: f32,
        pub y: f32,
        pub w: f32,
        pub physical_x: i32,
        pub physical_y: i32,
        pub start: usize,
        pub end: usize,
        pub cache_key_bits: u64,
        pub font_id: u64,
        pub glyph_id: u16,
        pub font_size_bits: u32,
        pub color: Option<Color>,
    }

    #[scarf(record)]
    #[derive(Clone, Debug, PartialEq)]
    pub struct RasterizedGlyph {
        pub line_index: usize,
        pub line_y: f32,
        pub x: f32,
        pub y: f32,
        pub w: f32,
        pub physical_x: i32,
        pub physical_y: i32,
        pub start: usize,
        pub end: usize,
        pub cache_key_bits: u64,
        pub color: Option<Color>,
        pub bitmap: GlyphBitmap,
    }

    struct GlyphCache {
        swash: ct::SwashCache,
        key_to_id: HashMap<ct::CacheKey, u64>,
        id_to_key: Vec<ct::CacheKey>,
        font_to_id: HashMap<ct::fontdb::ID, u64>,
    }

    impl GlyphCache {
        fn new() -> Self {
            Self {
                swash: ct::SwashCache::new(),
                key_to_id: HashMap::new(),
                id_to_key: Vec::new(),
                font_to_id: HashMap::new(),
            }
        }

        fn intern_cache_key(&mut self, key: ct::CacheKey) -> u64 {
            if let Some(&id) = self.key_to_id.get(&key) {
                return id;
            }
            let id = (self.id_to_key.len() + 1) as u64;
            self.id_to_key.push(key);
            self.key_to_id.insert(key, id);
            id
        }

        fn lookup_cache_key(&self, id: u64) -> Option<ct::CacheKey> {
            let idx = usize::try_from(id.checked_sub(1)?).ok()?;
            self.id_to_key.get(idx).copied()
        }

        fn intern_font_id(&mut self, font_id: ct::fontdb::ID) -> u64 {
            if let Some(&id) = self.font_to_id.get(&font_id) {
                return id;
            }
            let id = (self.font_to_id.len() + 1) as u64;
            self.font_to_id.insert(font_id, id);
            id
        }
    }

    #[scarf(object)]
    pub struct FontSystem {
        inner: Mutex<ct::FontSystem>,
        cache: Mutex<GlyphCache>,
    }

    #[scarf(object)]
    pub struct TextBuffer {
        inner: Mutex<ct::Buffer>,
    }

    fn sanitize_metrics(metrics: Metrics) -> ct::Metrics {
        let font_size = if metrics.font_size.is_finite() && metrics.font_size > 0.0 {
            metrics.font_size
        } else {
            14.0
        };
        let line_height = if metrics.line_height.is_finite() && metrics.line_height > 0.0 {
            metrics.line_height
        } else {
            font_size * 1.2
        };
        ct::Metrics::new(font_size, line_height)
    }

    fn sanitize_dim(v: Option<f32>) -> Option<f32> {
        v.and_then(|x| x.is_finite().then(|| x.max(0.0)))
    }

    fn to_wrap(wrap: Wrap) -> ct::Wrap {
        match wrap {
            Wrap::None => ct::Wrap::None,
            Wrap::Glyph => ct::Wrap::Glyph,
            Wrap::Word => ct::Wrap::Word,
            Wrap::WordOrGlyph => ct::Wrap::WordOrGlyph,
        }
    }

    fn to_align(align: Align) -> ct::Align {
        match align {
            Align::Left => ct::Align::Left,
            Align::Right => ct::Align::Right,
            Align::Center => ct::Align::Center,
            Align::Justified => ct::Align::Justified,
            Align::End => ct::Align::End,
        }
    }

    fn to_weight(weight: Weight) -> ct::Weight {
        match weight {
            Weight::Thin => ct::Weight::THIN,
            Weight::ExtraLight => ct::Weight::EXTRA_LIGHT,
            Weight::Light => ct::Weight::LIGHT,
            Weight::Normal => ct::Weight::NORMAL,
            Weight::Medium => ct::Weight::MEDIUM,
            Weight::SemiBold => ct::Weight::SEMIBOLD,
            Weight::Bold => ct::Weight::BOLD,
            Weight::ExtraBold => ct::Weight::EXTRA_BOLD,
            Weight::Black => ct::Weight::BLACK,
        }
    }

    fn to_style(style: Style) -> ct::Style {
        match style {
            Style::Normal => ct::Style::Normal,
            Style::Italic => ct::Style::Italic,
            Style::Oblique => ct::Style::Oblique,
        }
    }

    fn to_ct_color(color: Color) -> ct::Color {
        ct::Color::rgba(color.r, color.g, color.b, color.a)
    }

    fn from_ct_color(color: ct::Color) -> Color {
        Color {
            r: color.r(),
            g: color.g(),
            b: color.b(),
            a: color.a(),
        }
    }

    fn build_attrs(attrs: &Attrs) -> ct::Attrs<'_> {
        let mut out = ct::Attrs::new()
            .weight(to_weight(attrs.weight))
            .style(to_style(attrs.style));
        if let Some(family) = attrs.family.as_deref()
            && !family.is_empty()
        {
            out = out.family(ct::Family::Name(family));
        } else if attrs.monospace {
            out = out.family(ct::Family::Monospace);
        }
        out
    }

    fn build_buffer(
        fs: &mut ct::FontSystem,
        text: &str,
        metrics: Metrics,
        width: Option<f32>,
        height: Option<f32>,
        wrap: Wrap,
        align: Option<Align>,
        attrs: &Attrs,
    ) -> ct::Buffer {
        let mut buffer = ct::Buffer::new(fs, sanitize_metrics(metrics));
        buffer.set_wrap(to_wrap(wrap));
        buffer.set_size(width, height);
        let ct_attrs = build_attrs(attrs);
        buffer.set_text(text, &ct_attrs, ct::Shaping::Advanced, align.map(to_align));
        buffer.shape_until_scroll(fs, false);
        buffer
    }

    fn empty_layout_size(text: &str, metrics: Metrics) -> LayoutSize {
        if text.is_empty() {
            return LayoutSize {
                width: 0.0,
                height: 0.0,
                line_count: 0,
            };
        }
        let m = sanitize_metrics(metrics);
        let line_count = text.split('\n').count();
        LayoutSize {
            width: 0.0,
            height: line_count as f32 * m.line_height,
            line_count,
        }
    }

    fn compute_layout_size(buffer: &ct::Buffer) -> LayoutSize {
        let mut max_w: f32 = 0.0;
        let mut total_h: f32 = 0.0;
        let mut line_count: usize = 0;
        for run in buffer.layout_runs() {
            max_w = max_w.max(run.line_w);
            total_h = total_h.max(run.line_top + run.line_height);
            line_count += 1;
        }
        LayoutSize {
            width: max_w,
            height: total_h,
            line_count,
        }
    }

    fn swash_image_to_bitmap(image: &ct::SwashImage) -> Option<GlyphBitmap> {
        let width = image.placement.width;
        let height = image.placement.height;
        if width == 0 || height == 0 {
            return None;
        }
        let (is_color, data) = match image.content {
            ct::SwashContent::Mask => (false, image.data.clone()),
            ct::SwashContent::Color => (true, image.data.clone()),
            ct::SwashContent::SubpixelMask => {
                let (chunks, _) = image.data.as_chunks::<3>();
                let alpha = chunks
                    .iter()
                    .map(|rgb| {
                        ((u16::from(rgb[0]) + u16::from(rgb[1]) + u16::from(rgb[2])) / 3) as u8
                    })
                    .collect();
                (false, alpha)
            }
        };
        Some(GlyphBitmap {
            width,
            height,
            left: image.placement.left,
            top: image.placement.top,
            is_color,
            data,
        })
    }

    #[inline]
    fn blend_pixel(dst: &mut [u8], sr: u8, sg: u8, sb: u8, sa: u8) {
        if sa == 0 {
            return;
        }
        if sa == 255 {
            dst[0] = sr;
            dst[1] = sg;
            dst[2] = sb;
            dst[3] = 255;
            return;
        }
        let sa16 = u16::from(sa);
        let inv = 255 - sa16;
        let sp_r = (u16::from(sr) * sa16 + 127) / 255;
        let sp_g = (u16::from(sg) * sa16 + 127) / 255;
        let sp_b = (u16::from(sb) * sa16 + 127) / 255;

        let out_r = sp_r + (u16::from(dst[0]) * inv + 127) / 255;
        let out_g = sp_g + (u16::from(dst[1]) * inv + 127) / 255;
        let out_b = sp_b + (u16::from(dst[2]) * inv + 127) / 255;
        let out_a = sa16 + (u16::from(dst[3]) * inv + 127) / 255;

        dst[0] = out_r.min(255) as u8;
        dst[1] = out_g.min(255) as u8;
        dst[2] = out_b.min(255) as u8;
        dst[3] = out_a.min(255) as u8;
    }

    fn rgba_byte_len(width: u32, height: u32) -> Result<usize, CosmicError> {
        if width == 0 || height == 0 {
            return Err(CosmicError::InvalidDimensions { width, height });
        }
        (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(CosmicError::InvalidDimensions { width, height })
    }

    fn draw_buffer_rgba(
        buffer: &mut ct::Buffer,
        fs: &mut ct::FontSystem,
        swash: &mut ct::SwashCache,
        width: u32,
        height: u32,
        default_color: Color,
        target: &mut [u8],
    ) -> LayoutSize {
        buffer.shape_until_scroll(fs, false);
        let layout = compute_layout_size(buffer);
        let stride = width as usize * 4;
        buffer.draw(
            fs,
            swash,
            to_ct_color(default_color),
            |x, y, w, h, px_color| {
                let sa = px_color.a();
                if sa == 0 || w == 0 || h == 0 {
                    return;
                }
                let x0 = x.max(0);
                let y0 = y.max(0);
                let x1 = i64::from(x)
                    .saturating_add(i64::from(w))
                    .min(i64::from(width));
                let y1 = i64::from(y)
                    .saturating_add(i64::from(h))
                    .min(i64::from(height));
                if x1 <= i64::from(x0) || y1 <= i64::from(y0) {
                    return;
                }
                let sr = px_color.r();
                let sg = px_color.g();
                let sb = px_color.b();
                for py in (y0 as usize)..(y1 as usize) {
                    let row = &mut target[py * stride..(py + 1) * stride];
                    for px in (x0 as usize)..(x1 as usize) {
                        let off = px * 4;
                        blend_pixel(&mut row[off..off + 4], sr, sg, sb, sa);
                    }
                }
            },
        );
        layout
    }

    impl FontSystem {
        #[scarf(export)]
        pub fn new() -> Self {
            Self {
                inner: Mutex::new(ct::FontSystem::new()),
                cache: Mutex::new(GlyphCache::new()),
            }
        }

        #[scarf(export)]
        pub fn new_empty() -> Self {
            Self {
                inner: Mutex::new(ct::FontSystem::new_with_locale_and_db(
                    "en-US".to_string(),
                    ct::fontdb::Database::new(),
                )),
                cache: Mutex::new(GlyphCache::new()),
            }
        }

        #[scarf(export)]
        pub fn load_font_bytes(&self, data: &[u8]) {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            fs.db_mut().load_font_data(data.to_vec());
        }

        #[scarf(export)]
        pub fn load_font_file(&self, path: &str) -> Result<(), CosmicError> {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            fs.db_mut()
                .load_font_file(path)
                .map_err(|e| CosmicError::Font(e.to_string()))
        }

        #[scarf(export)]
        pub fn font_face_count(&self) -> usize {
            let fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            fs.db().len()
        }

        #[scarf(export)]
        pub fn new_buffer(&self, metrics: Metrics) -> TextBuffer {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let buffer = ct::Buffer::new(&mut fs, sanitize_metrics(metrics));
            TextBuffer {
                inner: Mutex::new(buffer),
            }
        }

        #[scarf(export)]
        pub fn rasterize_glyph(&self, cache_key_bits: u64) -> Option<GlyphBitmap> {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            let key = cache.lookup_cache_key(cache_key_bits)?;
            let image = cache.swash.get_image(&mut fs, key).as_ref()?;
            swash_image_to_bitmap(image)
        }

        #[scarf(export)]
        pub fn measure(
            &self,
            text: &str,
            metrics: Metrics,
            max_width: f32,
            wrap: Wrap,
            attrs: Attrs,
        ) -> LayoutSize {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            if fs.db().is_empty() {
                return empty_layout_size(text, metrics);
            }
            let width = (max_width.is_finite() && max_width > 0.0).then_some(max_width);
            let buffer = build_buffer(&mut fs, text, metrics, width, None, wrap, None, &attrs);
            compute_layout_size(&buffer)
        }

        #[scarf(export)]
        pub fn render_rgba_into(
            &self,
            text: &str,
            metrics: Metrics,
            width: u32,
            height: u32,
            wrap: Wrap,
            align: Align,
            color: Color,
            attrs: Attrs,
            dst: &mut [u8],
        ) -> Result<LayoutSize, CosmicError> {
            let byte_len = rgba_byte_len(width, height)?;
            if dst.len() < byte_len {
                return Err(CosmicError::BufferTooSmall {
                    need: byte_len,
                    got: dst.len(),
                });
            }
            let target = &mut dst[..byte_len];
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            if fs.db().is_empty() {
                return Ok(empty_layout_size(text, metrics));
            }
            let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buffer = build_buffer(
                &mut fs,
                text,
                metrics,
                Some(width as f32),
                Some(height as f32),
                wrap,
                Some(align),
                &attrs,
            );
            Ok(draw_buffer_rgba(
                &mut buffer,
                &mut fs,
                &mut cache.swash,
                width,
                height,
                color,
                target,
            ))
        }

        #[scarf(export)]
        pub fn render_rgba(
            &self,
            text: &str,
            metrics: Metrics,
            width: u32,
            height: u32,
            wrap: Wrap,
            align: Align,
            color: Color,
            attrs: Attrs,
        ) -> Result<OwnedBytes, CosmicError> {
            let byte_len = rgba_byte_len(width, height)?;
            let mut buf = vec![0u8; byte_len];
            self.render_rgba_into(
                text, metrics, width, height, wrap, align, color, attrs, &mut buf,
            )?;
            Ok(OwnedBytes::new(buf))
        }

        #[scarf(export)]
        pub fn layout_glyphs(
            &self,
            text: &str,
            metrics: Metrics,
            max_width: f32,
            wrap: Wrap,
            attrs: Attrs,
        ) -> Vec<PositionedGlyph> {
            let mut fs = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            if fs.db().is_empty() {
                return Vec::new();
            }
            let width = (max_width.is_finite() && max_width > 0.0).then_some(max_width);
            let buffer = build_buffer(&mut fs, text, metrics, width, None, wrap, None, &attrs);
            let mut glyphs = Vec::new();
            for run in buffer.layout_runs() {
                for g in run.glyphs {
                    glyphs.push(PositionedGlyph {
                        line_index: run.line_i,
                        x: g.x,
                        y: run.line_y + g.y,
                        w: g.w,
                        start: g.start,
                        end: g.end,
                    });
                }
            }
            glyphs
        }
    }

    impl TextBuffer {
        #[scarf(export)]
        pub fn set_size(&self, fs: &FontSystem, width: Option<f32>, height: Option<f32>) {
            let mut fs_guard = fs.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            buf.set_size(sanitize_dim(width), sanitize_dim(height));
            buf.shape_until_scroll(&mut fs_guard, false);
        }

        #[scarf(export)]
        pub fn set_metrics(&self, fs: &FontSystem, metrics: Metrics) {
            let mut fs_guard = fs.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            buf.set_metrics(sanitize_metrics(metrics));
            buf.shape_until_scroll(&mut fs_guard, false);
        }

        #[scarf(export)]
        pub fn set_wrap(&self, fs: &FontSystem, wrap: Wrap) {
            let mut fs_guard = fs.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            buf.set_wrap(to_wrap(wrap));
            buf.shape_until_scroll(&mut fs_guard, false);
        }

        #[scarf(export)]
        pub fn set_text(&self, fs: &FontSystem, text: &str, attrs: Attrs) {
            let mut fs_guard = fs.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let ct_attrs = build_attrs(&attrs);
            buf.set_text(text, &ct_attrs, ct::Shaping::Advanced, None);
            buf.shape_until_scroll(&mut fs_guard, false);
        }

        #[scarf(export)]
        pub fn set_rich_text(
            &self,
            fs: &FontSystem,
            spans: Vec<RichSpan>,
            default_attrs: Attrs,
            align: Option<Align>,
        ) {
            let mut fs_guard = fs.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let default_ct = build_attrs(&default_attrs);
            let span_items: Vec<(&str, ct::Attrs<'_>)> = spans
                .iter()
                .map(|s| {
                    let mut a = build_attrs(&s.attrs);
                    if let Some(c) = s.color {
                        a = a.color(to_ct_color(c));
                    }
                    (s.text.as_str(), a)
                })
                .collect();
            buf.set_rich_text(
                span_items,
                &default_ct,
                ct::Shaping::Advanced,
                align.map(to_align),
            );
            buf.shape_until_scroll(&mut fs_guard, false);
        }

        #[scarf(export)]
        pub fn shape(&self, fs: &FontSystem) {
            let mut fs_guard = fs.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            buf.shape_until_scroll(&mut fs_guard, false);
        }

        #[scarf(export)]
        pub fn measure(&self) -> LayoutSize {
            let buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            compute_layout_size(&buf)
        }

        #[scarf(export)]
        pub fn hit_test(&self, x: f32, y: f32) -> Option<CursorHit> {
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            let buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            buf.hit(x, y).map(|c| CursorHit {
                line: c.line,
                index: c.index,
            })
        }

        #[scarf(export)]
        pub fn layout_lines(&self) -> Vec<LineLayout> {
            let buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            buf.layout_runs()
                .map(|run| LineLayout {
                    line_index: run.line_i,
                    line_y: run.line_y,
                    line_top: run.line_top,
                    line_height: run.line_height,
                    width: run.line_w,
                })
                .collect()
        }

        #[scarf(export)]
        pub fn shaped_glyphs(&self, fs: &FontSystem) -> Vec<ShapedGlyph> {
            let mut cache = fs.cache.lock().unwrap_or_else(PoisonError::into_inner);
            let buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut glyphs = Vec::new();
            for run in buf.layout_runs() {
                for g in run.glyphs {
                    let physical = g.physical((0.0, run.line_y), 1.0);
                    let cache_key_bits = cache.intern_cache_key(physical.cache_key);
                    let font_id = cache.intern_font_id(g.font_id);
                    glyphs.push(ShapedGlyph {
                        line_index: run.line_i,
                        line_y: run.line_y,
                        x: g.x,
                        y: run.line_y + g.y,
                        w: g.w,
                        physical_x: physical.x,
                        physical_y: physical.y,
                        start: g.start,
                        end: g.end,
                        cache_key_bits,
                        font_id,
                        glyph_id: g.glyph_id,
                        font_size_bits: g.font_size.to_bits(),
                        color: g.color_opt.map(from_ct_color),
                    });
                }
            }
            glyphs
        }

        #[scarf(export)]
        pub fn rasterize_glyphs(&self, fs: &FontSystem) -> Vec<RasterizedGlyph> {
            let mut fs_guard = fs.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut cache = fs.cache.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            buf.shape_until_scroll(&mut fs_guard, false);
            let mut out = Vec::new();
            for run in buf.layout_runs() {
                for g in run.glyphs {
                    let physical = g.physical((0.0, run.line_y), 1.0);
                    let cache_key_bits = cache.intern_cache_key(physical.cache_key);
                    let Some(image) = cache
                        .swash
                        .get_image(&mut fs_guard, physical.cache_key)
                        .as_ref()
                    else {
                        continue;
                    };
                    let Some(bitmap) = swash_image_to_bitmap(image) else {
                        continue;
                    };
                    out.push(RasterizedGlyph {
                        line_index: run.line_i,
                        line_y: run.line_y,
                        x: g.x,
                        y: run.line_y + g.y,
                        w: g.w,
                        physical_x: physical.x,
                        physical_y: physical.y,
                        start: g.start,
                        end: g.end,
                        cache_key_bits,
                        color: g.color_opt.map(from_ct_color),
                        bitmap,
                    });
                }
            }
            out
        }

        #[scarf(export)]
        pub fn render_rgba_into(
            &self,
            fs: &FontSystem,
            width: u32,
            height: u32,
            default_color: Color,
            dst: &mut [u8],
        ) -> Result<LayoutSize, CosmicError> {
            let byte_len = rgba_byte_len(width, height)?;
            if dst.len() < byte_len {
                return Err(CosmicError::BufferTooSmall {
                    need: byte_len,
                    got: dst.len(),
                });
            }
            let target = &mut dst[..byte_len];
            let mut fs_guard = fs.inner.lock().unwrap_or_else(PoisonError::into_inner);
            let mut cache = fs.cache.lock().unwrap_or_else(PoisonError::into_inner);
            let mut buf = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            Ok(draw_buffer_rgba(
                &mut buf,
                &mut fs_guard,
                &mut cache.swash,
                width,
                height,
                default_color,
                target,
            ))
        }

        #[scarf(export)]
        pub fn render_rgba(
            &self,
            fs: &FontSystem,
            width: u32,
            height: u32,
            default_color: Color,
        ) -> Result<OwnedBytes, CosmicError> {
            let byte_len = rgba_byte_len(width, height)?;
            let mut out = vec![0u8; byte_len];
            self.render_rgba_into(fs, width, height, default_color, &mut out)?;
            Ok(OwnedBytes::new(out))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::cosmictext::{
        Align, Attrs, Color, CosmicError, FontSystem, Metrics, RichSpan, Style, Weight, Wrap,
    };

    fn default_attrs() -> Attrs {
        Attrs {
            family: None,
            weight: Weight::Normal,
            style: Style::Normal,
            monospace: false,
        }
    }

    #[test]
    fn empty_font_system_counts_and_errors() {
        let fs = FontSystem::new_empty();
        assert_eq!(fs.font_face_count(), 0);

        let metrics = Metrics {
            font_size: 16.0,
            line_height: 20.0,
        };
        let size = fs.measure("hello\nworld", metrics, 0.0, Wrap::Word, default_attrs());
        assert_eq!(size.line_count, 2);
        assert!(size.height >= 40.0);

        let err = fs
            .render_rgba_into(
                "hi",
                metrics,
                0,
                16,
                Wrap::Word,
                Align::Left,
                Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                default_attrs(),
                &mut [],
            )
            .unwrap_err();
        assert_eq!(
            err,
            CosmicError::InvalidDimensions {
                width: 0,
                height: 16
            }
        );

        let mut small = [0u8; 8];
        let err = fs
            .render_rgba_into(
                "hi",
                metrics,
                10,
                10,
                Wrap::Word,
                Align::Left,
                Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                default_attrs(),
                &mut small,
            )
            .unwrap_err();
        assert_eq!(err, CosmicError::BufferTooSmall { need: 400, got: 8 });

        let err = fs.load_font_file("/nonexistent/path/font.ttf").unwrap_err();
        assert!(matches!(err, CosmicError::Font(_)));

        assert!(fs.rasterize_glyph(0).is_none());
        assert!(fs.rasterize_glyph(999).is_none());
    }

    #[test]
    fn system_font_measure_layout_and_render() {
        let fs = FontSystem::new();
        let metrics = Metrics {
            font_size: 16.0,
            line_height: 20.0,
        };
        let layout = fs.measure(
            "Hello cosmic-text",
            metrics,
            200.0,
            Wrap::Word,
            default_attrs(),
        );
        assert!(layout.line_count >= 1);
        assert!(layout.height >= 20.0);

        let glyphs = fs.layout_glyphs("Hello", metrics, 200.0, Wrap::Word, default_attrs());
        let rgba = fs
            .render_rgba(
                "Hello",
                metrics,
                128,
                32,
                Wrap::Word,
                Align::Left,
                Color {
                    r: 255,
                    g: 128,
                    b: 64,
                    a: 255,
                },
                default_attrs(),
            )
            .unwrap();
        assert_eq!(rgba.len(), 128 * 32 * 4);

        if fs.font_face_count() > 0 {
            assert!(layout.width > 0.0);
            assert!(!glyphs.is_empty());
            let non_zero_alpha = rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0);
            assert!(non_zero_alpha, "expected rendered glyph pixels");
        }
    }

    #[test]
    fn persistent_text_buffer_rich_text_and_glyph_atlas() {
        let fs = FontSystem::new();
        let metrics = Metrics {
            font_size: 18.0,
            line_height: 24.0,
        };
        let buf = fs.new_buffer(metrics);
        buf.set_size(&fs, Some(180.0), Some(120.0));
        buf.set_wrap(&fs, Wrap::Word);
        buf.set_text(&fs, "Hello persistent buffer\nSecond line", default_attrs());
        buf.shape(&fs);

        let sz = buf.measure();
        assert!(sz.line_count >= 2);
        assert!(sz.height >= 48.0);

        let lines = buf.layout_lines();
        assert_eq!(lines.len(), sz.line_count);
        assert_eq!(lines[0].line_index, 0);
        assert!(lines[1].line_top >= lines[0].line_height);

        let hit = buf.hit_test(4.0, 4.0);
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().line, 0);
        assert!(buf.hit_test(f32::NAN, 0.0).is_none());

        // Rich text with multiple styles and explicit per-span colors.
        let red = Color {
            r: 255,
            g: 32,
            b: 32,
            a: 255,
        };
        let blue = Color {
            r: 32,
            g: 128,
            b: 255,
            a: 255,
        };
        let bold_attrs = Attrs {
            family: None,
            weight: Weight::Bold,
            style: Style::Normal,
            monospace: false,
        };
        let italic_attrs = Attrs {
            family: None,
            weight: Weight::Normal,
            style: Style::Italic,
            monospace: false,
        };
        buf.set_rich_text(
            &fs,
            vec![
                RichSpan {
                    text: "Bold ".to_string(),
                    attrs: bold_attrs,
                    color: Some(red),
                },
                RichSpan {
                    text: "Italic".to_string(),
                    attrs: italic_attrs,
                    color: Some(blue),
                },
            ],
            default_attrs(),
            Some(Align::Left),
        );
        buf.set_metrics(
            &fs,
            Metrics {
                font_size: 20.0,
                line_height: 26.0,
            },
        );

        let mut dst = vec![0u8; 200 * 64 * 4];
        let rendered_layout = buf
            .render_rgba_into(
                &fs,
                200,
                64,
                Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                &mut dst,
            )
            .unwrap();
        assert!(rendered_layout.line_count >= 1);

        let shaped = buf.shaped_glyphs(&fs);
        let rasterized = buf.rasterize_glyphs(&fs);

        if fs.font_face_count() > 0 {
            assert!(!shaped.is_empty());
            assert!(shaped.iter().any(|g| g.color == Some(red)));
            assert!(shaped.iter().any(|g| g.color == Some(blue)));
            assert!(!rasterized.is_empty());

            for rg in &rasterized {
                assert!(rg.bitmap.width > 0 && rg.bitmap.height > 0);
                let bpp = if rg.bitmap.is_color { 4 } else { 1 };
                assert_eq!(
                    rg.bitmap.data.len(),
                    (rg.bitmap.width as usize) * (rg.bitmap.height as usize) * bpp
                );
                let single = fs.rasterize_glyph(rg.cache_key_bits).unwrap();
                assert_eq!(single, rg.bitmap);
            }

            let has_red = dst
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] > 0 && px[0] > px[2]);
            let has_blue = dst
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] > 0 && px[2] > px[0]);
            assert!(
                has_red && has_blue,
                "expected red and blue rich text pixels"
            );
        }
    }
}
