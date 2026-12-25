//! Pictures of the content of the files, the same ones that the system shows on its folders.

use std::path::Path;

use image::RgbaImage;
use slu_utils::windows::{Com, WindowsString};
use windows::Win32::{
    Foundation::SIZE,
    UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY},
};
use windows_core::Owned;

use crate::{error::Result, windows_api::icon::convert_hbitmap_to_rgba_image};

/// The picture fits in a square of this size. It's an error if the content of the file can't be
/// shown.
pub fn file_thumbnail(path: &Path, size: u32) -> Result<RgbaImage> {
    let path = WindowsString::from(path);
    let size = SIZE {
        cx: size as i32,
        cy: size as i32,
    };
    Com::run_with_context(|| unsafe {
        let file: IShellItemImageFactory = SHCreateItemFromParsingName(path.as_pcwstr(), None)?;
        let bitmap = Owned::new(file.GetImage(size, SIIGBF_THUMBNAILONLY)?);
        convert_hbitmap_to_rgba_image(*bitmap)
    })
}
