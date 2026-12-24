//! Decodes posters with the codecs that are part of Windows.

use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::Result;

use crate::gfx::Pixels;
use crate::gfx::image::cover;

/// A worker thread that calls [`decode_cover`] holds one of these.
pub struct Decoding(());

impl Decoding {
    pub fn start() -> Option<Self> {
        // SAFETY: matched by `CoUninitialize` when this is dropped.
        let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        ready.is_ok().then_some(Self(()))
    }
}

impl Drop for Decoding {
    fn drop(&mut self) {
        // SAFETY: see `start`. All COM objects of `decode_cover` are gone.
        unsafe { CoUninitialize() };
    }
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
