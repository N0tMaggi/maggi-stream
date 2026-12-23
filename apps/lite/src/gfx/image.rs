//! Decodes posters with the codecs that are part of Windows.

use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::Result;

/// Premultiplied BGRA rows without padding.
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Box<[u8]>,
}

/// Scales an encoded image so that it covers `width` by `height` and cuts off
/// the rest. The decoder skips detail that would be scaled away, so the full
/// picture is never in memory. The calling thread needs COM.
pub fn decode_cover(encoded: &[u8], width: u32, height: u32) -> Result<Pixels> {
    // SAFETY: plain COM calls. `stream` reads from `encoded` and is gone before
    // this function returns, the output buffer has the size it is announced with.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(encoded)?;
        let decoder = factory.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut full_width, mut full_height) = (0, 0);
        frame.GetSize(&mut full_width, &mut full_height)?;
        let cover = cover((full_width, full_height), (width, height));

        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(
            &frame,
            cover.width,
            cover.height,
            WICBitmapInterpolationModeFant,
        )?;
        let clipper = factory.CreateBitmapClipper()?;
        let area = WICRect {
            X: cover.x as i32,
            Y: cover.y as i32,
            Width: width as i32,
            Height: height as i32,
        };
        clipper.Initialize(&scaler, &area)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &clipper,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let stride = width * 4;
        let mut data = vec![0; (stride * height) as usize].into_boxed_slice();
        converter.CopyPixels(std::ptr::null(), stride, &mut data)?;
        Ok(Pixels {
            width,
            height,
            data,
        })
    }
}

#[derive(Debug, PartialEq)]
struct Cover {
    width: u32,
    height: u32,
    x: u32,
    y: u32,
}

fn cover(source: (u32, u32), target: (u32, u32)) -> Cover {
    let ratio = |target: u32, source: u32| f64::from(target) / f64::from(source.max(1));
    let factor = ratio(target.0, source.0).max(ratio(target.1, source.1));
    let scaled =
        |source: u32, target: u32| ((f64::from(source) * factor).round() as u32).max(target);
    let (width, height) = (scaled(source.0, target.0), scaled(source.1, target.1));
    Cover {
        width,
        height,
        x: (width - target.0) / 2,
        y: (height - target.1) / 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_the_target_and_centers_the_rest() {
        let wide = cover((1920, 1080), (160, 240));
        assert_eq!((wide.height, wide.y), (240, 0));
        assert_eq!(wide.width, 427);
        assert_eq!(wide.x, 133);
        let same = cover((160, 240), (160, 240));
        assert_eq!((same.width, same.height, same.x, same.y), (160, 240, 0, 0));
    }

    #[test]
    fn a_broken_size_does_not_divide_by_zero() {
        let broken = cover((0, 0), (10, 10));
        assert!(broken.width >= 10 && broken.height >= 10);
    }
}
