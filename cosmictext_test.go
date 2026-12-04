package cosmictext

import (
	"bytes"
	"errors"
	"math"
	"os"
	"testing"

	scarf "github.com/ekesti/scarf/runtime"
)

func initTestLib(t testing.TB) {
	t.Helper()
	if p := os.Getenv("SCARF_TEST_LIB"); p != "" {
		SetDefaultOptions(scarf.WithPath(p))
		if err := Init(); err != nil {
			t.Fatalf("Init(%q): %v", p, err)
		}
		return
	}
	if err := Init(); err != nil {
		if os.Getenv("SCARF_REQUIRE_EMBEDDED") != "" {
			t.Fatalf("Init (embedded required): %v", err)
		}
		t.Skipf("native library unavailable (set SCARF_TEST_LIB or build release embed): %v", err)
	}
}

func ptr[T any](v T) *T {
	return &v
}

func TestEmptyFontSystemAndErrors(t *testing.T) {
	initTestLib(t)

	fs := FontSystemNewEmpty()
	defer fs.Close()

	if got := fs.FontFaceCount(); got != 0 {
		t.Fatalf("FontFaceCount = %d, want 0", got)
	}

	metrics := Metrics{FontSize: 16, LineHeight: 20}
	sz := fs.Measure("hello\nworld", metrics, 0, WrapWord, DefaultAttrs())
	if sz.LineCount != 2 || sz.Height < 40 {
		t.Fatalf("Measure = %+v, want 2 lines with height >= 40", sz)
	}

	if glyphs := fs.LayoutGlyphs("hello", metrics, 100, WrapWord, DefaultAttrs()); len(glyphs) != 0 {
		t.Fatalf("expected 0 glyphs for empty font system, got %d", len(glyphs))
	}

	// Invalid bytes do not crash and leave face count unchanged.
	fs.LoadFontBytes([]byte("not a font"))
	if got := fs.FontFaceCount(); got != 0 {
		t.Fatalf("FontFaceCount after invalid bytes = %d, want 0", got)
	}

	if bm := fs.RasterizeGlyph(0); bm != nil {
		t.Fatalf("expected nil bitmap for cache key 0, got %+v", bm)
	}
	if bm := fs.RasterizeGlyph(9999); bm != nil {
		t.Fatalf("expected nil bitmap for unknown cache key, got %+v", bm)
	}

	white := Color{R: 255, G: 255, B: 255, A: 255}

	// BufferTooSmall typed error.
	_, err := fs.RenderRgbaInto("hi", metrics, 16, 16, WrapWord, AlignLeft, white, DefaultAttrs(), make([]byte, 8))
	var tooSmall CosmicErrorBufferTooSmall
	if !errors.As(err, &tooSmall) || tooSmall.Need != 16*16*4 || tooSmall.Got != 8 {
		t.Fatalf("expected CosmicErrorBufferTooSmall{Need:1024 Got:8}, got %T (%v)", err, err)
	}

	// InvalidDimensions typed error.
	_, err = fs.RenderRgbaInto("hi", metrics, 0, 16, WrapWord, AlignLeft, white, DefaultAttrs(), nil)
	var invalidDim CosmicErrorInvalidDimensions
	if !errors.As(err, &invalidDim) || invalidDim.Width != 0 || invalidDim.Height != 16 {
		t.Fatalf("expected CosmicErrorInvalidDimensions{0, 16}, got %T (%v)", err, err)
	}

	_, err = fs.RenderImage("hi", metrics, 0, 16, WrapWord, AlignLeft, white, DefaultAttrs())
	if !errors.As(err, &invalidDim) {
		t.Fatalf("RenderImage expected CosmicErrorInvalidDimensions, got %T (%v)", err, err)
	}

	// LoadFontFile typed error for missing file.
	err = fs.LoadFontFile("/nonexistent/path/to/font.ttf")
	var fontErr CosmicErrorFont
	if !errors.As(err, &fontErr) {
		t.Fatalf("expected CosmicErrorFont, got %T (%v)", err, err)
	}
}

func TestSystemFontsMeasureLayoutAndRender(t *testing.T) {
	initTestLib(t)

	fs := NewFontSystem()
	defer fs.Close()

	metrics := Metrics{FontSize: 18, LineHeight: 24}
	text := "Hello cosmic-text from zero-cgo Go!"
	attrs := DefaultAttrs()

	sz := fs.Measure(text, metrics, 120, WrapWord, attrs)
	if sz.LineCount < 1 || sz.Height < 24 {
		t.Fatalf("Measure = %+v, want >= 1 line and height >= 24", sz)
	}

	glyphs := fs.LayoutGlyphs(text, metrics, 120, WrapWord, attrs)

	white := Color{R: 255, G: 255, B: 255, A: 255}
	img, err := fs.RenderImage(text, metrics, 160, 80, WrapWord, AlignLeft, white, attrs)
	if err != nil {
		t.Fatalf("RenderImage: %v", err)
	}
	if img.Bounds().Dx() != 160 || img.Bounds().Dy() != 80 {
		t.Fatalf("bounds = %v, want 160x80", img.Bounds())
	}

	ob, err := fs.RenderRgba(text, metrics, 160, 80, WrapWord, AlignCenter, white, attrs)
	if err != nil {
		t.Fatalf("RenderRgba: %v", err)
	}
	defer ob.Close()
	if ob.Len() != 160*80*4 {
		t.Fatalf("OwnedBytes len = %d, want %d", ob.Len(), 160*80*4)
	}

	// RenderRgbaInto alpha-blends onto caller-owned buffer.
	canvas := make([]byte, 160*80*4)
	for i := 0; i < len(canvas); i += 4 {
		canvas[i] = 10
		canvas[i+1] = 20
		canvas[i+2] = 30
		canvas[i+3] = 255
	}
	layout, err := fs.RenderRgbaInto(text, metrics, 160, 80, WrapWord, AlignLeft, white, attrs, canvas)
	if err != nil {
		t.Fatalf("RenderRgbaInto: %v", err)
	}
	if layout.LineCount < 1 {
		t.Fatalf("RenderRgbaInto layout = %+v", layout)
	}

	if fs.FontFaceCount() > 0 {
		if sz.Width <= 0 {
			t.Fatalf("expected positive width with system fonts, got %+v", sz)
		}
		if len(glyphs) == 0 {
			t.Fatalf("expected non-empty positioned glyphs with system fonts")
		}
		for _, g := range glyphs {
			if g.Start > g.End || g.End > uint(len(text)) {
				t.Fatalf("glyph byte range out of bounds: %+v", g)
			}
		}

		nonZeroAlpha := false
		for i := 3; i < len(img.Pix); i += 4 {
			if img.Pix[i] > 0 {
				nonZeroAlpha = true
				break
			}
		}
		if !nonZeroAlpha {
			t.Fatalf("expected non-zero alpha pixels in rendered image")
		}

		blendedChanged := false
		for i := 0; i < len(canvas); i += 4 {
			if canvas[i] != 10 || canvas[i+1] != 20 || canvas[i+2] != 30 {
				blendedChanged = true
				break
			}
		}
		if !blendedChanged {
			t.Fatalf("expected RenderRgbaInto to blend text onto background canvas")
		}
	}
}

func TestPersistentTextBufferRichTextAndAtlas(t *testing.T) {
	initTestLib(t)

	fs := NewFontSystem()
	defer fs.Close()

	metrics := Metrics{FontSize: 18, LineHeight: 24}
	buf := fs.NewBuffer(metrics)
	defer buf.Close()

	buf.SetSize(fs, ptr(float32(180)), ptr(float32(120)))
	buf.SetWrap(fs, WrapWord)
	buf.SetText(fs, "Hello persistent buffer\nSecond line here", DefaultAttrs())
	buf.Shape(fs)

	sz := buf.Measure()
	if sz.LineCount < 2 || sz.Height < 48 {
		t.Fatalf("TextBuffer.Measure = %+v, want >= 2 lines and height >= 48", sz)
	}

	lines := buf.LayoutLines()
	if len(lines) != int(sz.LineCount) {
		t.Fatalf("LayoutLines len = %d, want %d", len(lines), sz.LineCount)
	}
	if lines[0].LineIndex != 0 {
		t.Fatalf("lines[0].LineIndex = %d, want 0", lines[0].LineIndex)
	}
	if lines[1].LineTop < lines[0].LineHeight {
		t.Fatalf("lines[1].LineTop = %v < lines[0].LineHeight = %v", lines[1].LineTop, lines[0].LineHeight)
	}

	hit := buf.HitTest(4, 4)
	if hit == nil || hit.Line != 0 {
		t.Fatalf("HitTest(4, 4) = %+v, want line 0", hit)
	}
	if nanHit := buf.HitTest(float32(math.NaN()), 0); nanHit != nil {
		t.Fatalf("HitTest(NaN, 0) = %+v, want nil", nanHit)
	}

	// Update metrics on existing buffer.
	buf.SetMetrics(fs, Metrics{FontSize: 20, LineHeight: 26})
	szAfter := buf.Measure()
	if szAfter.Height < 52 {
		t.Fatalf("Measure after SetMetrics = %+v, want height >= 52", szAfter)
	}

	// Multi-style rich text spans with distinct weights, styles, and colors.
	red := Color{R: 255, G: 32, B: 32, A: 255}
	blue := Color{R: 32, G: 128, B: 255, A: 255}
	boldAttrs := Attrs{Weight: WeightBold, Style: StyleNormal}
	italicAttrs := Attrs{Weight: WeightNormal, Style: StyleItalic}

	buf.SetRichText(
		fs,
		[]RichSpan{
			{Text: "Bold ", Attrs: boldAttrs, Color: ptr(red)},
			{Text: "Italic", Attrs: italicAttrs, Color: ptr(blue)},
		},
		DefaultAttrs(),
		ptr(AlignLeft),
	)

	white := Color{R: 255, G: 255, B: 255, A: 255}

	// Error paths on TextBuffer.RenderRgbaInto & RenderImage.
	_, err := buf.RenderRgbaInto(fs, 0, 32, white, nil)
	var invalidDim CosmicErrorInvalidDimensions
	if !errors.As(err, &invalidDim) {
		t.Fatalf("TextBuffer.RenderRgbaInto expected CosmicErrorInvalidDimensions, got %T (%v)", err, err)
	}
	_, err = buf.RenderImage(fs, 0, 32, white)
	if !errors.As(err, &invalidDim) {
		t.Fatalf("TextBuffer.RenderImage expected CosmicErrorInvalidDimensions, got %T (%v)", err, err)
	}
	_, err = buf.RenderRgbaInto(fs, 16, 16, white, make([]byte, 4))
	var tooSmall CosmicErrorBufferTooSmall
	if !errors.As(err, &tooSmall) || tooSmall.Need != 16*16*4 || tooSmall.Got != 4 {
		t.Fatalf("TextBuffer.RenderRgbaInto expected CosmicErrorBufferTooSmall, got %T (%v)", err, err)
	}

	// Render rich text via RenderRgbaInto, RenderRgba, and RenderImage.
	dst := make([]byte, 200*64*4)
	renderSz, err := buf.RenderRgbaInto(fs, 200, 64, white, dst)
	if err != nil {
		t.Fatalf("TextBuffer.RenderRgbaInto: %v", err)
	}
	if renderSz.LineCount < 1 {
		t.Fatalf("TextBuffer.RenderRgbaInto layout = %+v", renderSz)
	}

	ob, err := buf.RenderRgba(fs, 200, 64, white)
	if err != nil {
		t.Fatalf("TextBuffer.RenderRgba: %v", err)
	}
	defer ob.Close()
	if !bytes.Equal(ob.Bytes(), dst) {
		t.Fatalf("TextBuffer.RenderRgba and RenderRgbaInto outputs differ")
	}

	img, err := buf.RenderImage(fs, 200, 64, white)
	if err != nil {
		t.Fatalf("TextBuffer.RenderImage: %v", err)
	}
	if !bytes.Equal(img.Pix, dst) {
		t.Fatalf("TextBuffer.RenderImage and RenderRgbaInto outputs differ")
	}

	shaped := buf.ShapedGlyphs(fs)
	rasterized := buf.RasterizeGlyphs(fs)

	if fs.FontFaceCount() > 0 {
		if len(shaped) == 0 {
			t.Fatalf("expected non-empty ShapedGlyphs")
		}
		var sawRed, sawBlue bool
		for _, g := range shaped {
			if g.CacheKeyBits == 0 || g.FontId == 0 {
				t.Fatalf("expected non-zero CacheKeyBits and FontId, got %+v", g)
			}
			if g.Color != nil {
				if *g.Color == red {
					sawRed = true
				}
				if *g.Color == blue {
					sawBlue = true
				}
			}
		}
		if !sawRed || !sawBlue {
			t.Fatalf("expected both red and blue span colors in ShapedGlyphs (red=%v blue=%v)", sawRed, sawBlue)
		}

		if len(rasterized) == 0 {
			t.Fatalf("expected non-empty RasterizedGlyphs")
		}
		for _, rg := range rasterized {
			bm := rg.Bitmap
			if bm.Width == 0 || bm.Height == 0 {
				t.Fatalf("expected non-empty glyph bitmap, got %+v", bm)
			}
			bpp := uint32(1)
			if bm.IsColor {
				bpp = 4
			}
			if uint32(len(bm.Data)) != bm.Width*bm.Height*bpp {
				t.Fatalf("bitmap data len = %d, want %d (isColor=%v)", len(bm.Data), bm.Width*bm.Height*bpp, bm.IsColor)
			}
			single := fs.RasterizeGlyph(rg.CacheKeyBits)
			if single == nil {
				t.Fatalf("FontSystem.RasterizeGlyph(%d) returned nil", rg.CacheKeyBits)
			}
			if single.Width != bm.Width || single.Height != bm.Height ||
				single.Left != bm.Left || single.Top != bm.Top ||
				single.IsColor != bm.IsColor || !bytes.Equal(single.Data, bm.Data) {
				t.Fatalf("FontSystem.RasterizeGlyph mismatch: got %+v, want %+v", single, bm)
			}
		}

		var hasRedPx, hasBluePx bool
		for i := 0; i < len(dst); i += 4 {
			if dst[i+3] == 0 {
				continue
			}
			if dst[i] > dst[i+2] {
				hasRedPx = true
			}
			if dst[i+2] > dst[i] {
				hasBluePx = true
			}
		}
		if !hasRedPx || !hasBluePx {
			t.Fatalf("expected both red and blue pixels in rich text render (red=%v blue=%v)", hasRedPx, hasBluePx)
		}
	}
}
