//! Pictures in a format this client does not read itself, HEIC and AVIF above all, by what the system has for them: a
//! Mac reads both, Windows does where the person has its extensions for them, and Linux has nothing one can count on.

use ows_ui::capture::Picture;

/// The longest side of what is answered. No screen shows more, and a camera's own picture takes 200 MB.
#[cfg_attr(target_os = "linux", allow(dead_code))]
const LONGEST: u32 = 4096;

#[cfg(target_os = "macos")]
pub fn picture(bytes: &[u8]) -> Option<Picture> {
    use objc2_core_foundation::{
        CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType,
    };
    use objc2_core_graphics::CGImage;
    use std::ptr::NonNull;

    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        static kCGImageSourceCreateThumbnailFromImageAlways: &'static CFString;
        static kCGImageSourceCreateThumbnailWithTransform: &'static CFString;
        static kCGImageSourceThumbnailMaxPixelSize: &'static CFString;
        fn CGImageSourceCreateWithData(
            data: &CFData,
            options: Option<&CFDictionary>,
        ) -> Option<NonNull<CFType>>;
        fn CGImageSourceCreateThumbnailAtIndex(
            source: &CFType,
            index: usize,
            options: Option<&CFDictionary>,
        ) -> Option<NonNull<CGImage>>;
    }

    // SAFETY: the functions are declared as the system documents them. What a function with "Create" in its name answers
    // is ours to give back, which `CFRetained` does.
    unsafe {
        let data = CFData::from_bytes(bytes);
        let source = CFRetained::from_raw(CGImageSourceCreateWithData(&data, None)?);
        let longest = CFNumber::new_i32(LONGEST as i32);
        // It stands upright, as its camera was held.
        let wish = CFDictionary::<CFString, CFType>::from_slices(
            &[
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCGImageSourceCreateThumbnailWithTransform,
                kCGImageSourceThumbnailMaxPixelSize,
            ],
            &[CFBoolean::new(true), CFBoolean::new(true), &longest],
        );
        let image = CGImageSourceCreateThumbnailAtIndex(&source, 0, Some(wish.as_opaque()))?;
        crate::still::points(&CFRetained::from_raw(image))
    }
}

#[cfg(windows)]
pub fn picture(bytes: &[u8]) -> Option<Picture> {
    use windows::Win32::{
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
            WICBitmapInterpolationModeFant, WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        },
    };
    let read = || -> windows::core::Result<Picture> {
        // SAFETY: plain calls. `bytes` and `points` outlive what is told of them.
        unsafe {
            // It may be open already, in this way or the other. Both will do.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = factory.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = decoder.GetFrame(0)?;
            let (mut width, mut height) = (0, 0);
            frame.GetSize(&mut width, &mut height)?;
            let share = f64::from(LONGEST) / f64::from(width.max(height).max(1));
            let side = |side: u32| ((f64::from(side) * share.min(1.)).round() as u32).max(1);
            let (width, height) = (side(width), side(height));
            let shown = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &frame)?;
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&shown, width, height, WICBitmapInterpolationModeFant)?;
            let mut points = vec![0; width as usize * height as usize * 4];
            scaler.CopyPixels(std::ptr::null(), width * 4, &mut points)?;
            Ok(Picture::new(width, height, points))
        }
    };
    read().ok()
}

#[cfg(target_os = "linux")]
pub fn picture(_: &[u8]) -> Option<Picture> {
    None
}
