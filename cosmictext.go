package cosmictext

import (
	stdimage "image"
	"math"
)

// DefaultAttrs returns upright, normal-weight sans-serif text attributes.
func DefaultAttrs() Attrs {
	return Attrs{
		Weight: WeightNormal,
		Style:  StyleNormal,
	}
}

// RenderImage shapes, wraps, and rasterizes text into a premultiplied *image.RGBA.
func (o *FontSystem) RenderImage(
	text string,
	metrics Metrics,
	width, height uint32,
	wrap Wrap,
	align Align,
	color Color,
	attrs Attrs,
) (*stdimage.RGBA, error) {
	if width == 0 || height == 0 || uint64(width)*uint64(height) > math.MaxInt/4 {
		return nil, CosmicErrorInvalidDimensions{Width: width, Height: height}
	}
	img := stdimage.NewRGBA(stdimage.Rect(0, 0, int(width), int(height)))
	if _, err := o.RenderRgbaInto(text, metrics, width, height, wrap, align, color, attrs, img.Pix); err != nil {
		return nil, err
	}
	return img, nil
}

// RenderImage rasterizes the shaped TextBuffer into a premultiplied *image.RGBA.
func (o *TextBuffer) RenderImage(
	fs *FontSystem,
	width, height uint32,
	defaultColor Color,
) (*stdimage.RGBA, error) {
	if width == 0 || height == 0 || uint64(width)*uint64(height) > math.MaxInt/4 {
		return nil, CosmicErrorInvalidDimensions{Width: width, Height: height}
	}
	img := stdimage.NewRGBA(stdimage.Rect(0, 0, int(width), int(height)))
	if _, err := o.RenderRgbaInto(fs, width, height, defaultColor, img.Pix); err != nil {
		return nil, err
	}
	return img, nil
}
