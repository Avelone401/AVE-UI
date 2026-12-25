//! Icons of the interface.
//!
//! Embedding each one of them as a file makes the app very slow to compile, so all of them are
//! packed in a single one, see its layout on `scripts/build/steps/iconPack.ts`. The webviews still
//! load them from the path that each file would have, `/icons/<name>.svg`.

use std::{borrow::Cow, cmp::Ordering, sync::LazyLock};

use tauri::{
    App, Assets, Context, Wry,
    utils::assets::{AssetKey, AssetsIter, CspHash},
};

const MAGIC: &[u8] = b"AVEICON1";
const ICONS_PER_BLOCK: usize = 64;

/// Empty until the interface is built.
static ICONS: LazyLock<Option<PackedIcons>> =
    LazyLock::new(|| PackedIcons::read(include_bytes!("../gen/icons.pack")));

/// Source of an icon by its name, like `IoPower`.
pub fn svg(name: &str) -> Option<Vec<u8>> {
    ICONS.as_ref()?.svg(name)
}

/// Serves the icons together with the files of the interface.
pub fn add_to(context: &mut Context) {
    // the current assets are only given in exchange for others
    let files = context.set_assets(Box::new(AssetsWithIcons { files: None }));
    context.set_assets(Box::new(AssetsWithIcons { files: Some(files) }));
}

struct AssetsWithIcons {
    files: Option<Box<dyn Assets<Wry>>>,
}

impl Assets<Wry> for AssetsWithIcons {
    fn setup(&self, app: &App<Wry>) {
        if let Some(files) = &self.files {
            files.setup(app);
        }
    }

    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        icon_of_path(key.as_ref())
            .and_then(svg)
            .map(Cow::Owned)
            .or_else(|| self.files.as_ref()?.get(key))
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        match &self.files {
            Some(files) => files.iter(),
            None => Box::new(std::iter::empty()),
        }
    }

    fn csp_hashes(&self, html_path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        match &self.files {
            Some(files) => files.csp_hashes(html_path),
            None => Box::new(std::iter::empty()),
        }
    }
}

fn icon_of_path(path: &str) -> Option<&str> {
    path.strip_prefix("/icons/")?.strip_suffix(".svg")
}

/// Nothing is kept decompressed, the interface only uses some dozens of the icons.
struct PackedIcons<'a> {
    /// Sorted by their bytes.
    names: Parts<'a>,
    blocks: Parts<'a>,
}

impl<'a> PackedIcons<'a> {
    fn read(mut pack: &'a [u8]) -> Option<Self> {
        if pack.split_off(..MAGIC.len())? != MAGIC {
            return None;
        }
        let source_len = read_u32(&mut pack)?;
        pack.split_off(..source_len)?;

        let count = read_u32(&mut pack)?;
        Some(Self {
            names: Parts::read(&mut pack, count)?,
            blocks: Parts::read(&mut pack, count.div_ceil(ICONS_PER_BLOCK))?,
        })
    }

    fn svg(&self, name: &str) -> Option<Vec<u8>> {
        let index = self.names.binary_search(name.as_bytes())?;
        let mut block = self.blocks.get(index / ICONS_PER_BLOCK)?;

        let mut svgs = Vec::new();
        brotli_decompressor::BrotliDecompress(&mut block, &mut svgs).ok()?;
        svgs.split(|byte| *byte == 0)
            .nth(index % ICONS_PER_BLOCK)
            .map(<[u8]>::to_vec)
    }
}

/// Consecutive parts with different sizes: the offsets of all of them, followed by their data.
struct Parts<'a> {
    offsets: &'a [u8],
    data: &'a [u8],
}

impl<'a> Parts<'a> {
    /// Takes the parts from the beginning of the pack.
    fn read(pack: &mut &'a [u8], count: usize) -> Option<Self> {
        let offsets = pack.split_off(..count.checked_add(1)?.checked_mul(4)?)?;
        let data_len = read_u32(&mut &offsets[count * 4..])?;
        Some(Self {
            offsets,
            data: pack.split_off(..data_len)?,
        })
    }

    fn len(&self) -> usize {
        self.offsets.len() / 4 - 1
    }

    fn get(&self, index: usize) -> Option<&'a [u8]> {
        let mut offsets = self.offsets.get(index * 4..)?;
        let start = read_u32(&mut offsets)?;
        let end = read_u32(&mut offsets)?;
        self.data.get(start..end)
    }

    fn binary_search(&self, wanted: &[u8]) -> Option<usize> {
        let (mut start, mut end) = (0, self.len());
        while start < end {
            let middle = start.midpoint(end);
            match self.get(middle)?.cmp(wanted) {
                Ordering::Less => start = middle + 1,
                Ordering::Greater => end = middle,
                Ordering::Equal => return Some(middle),
            }
        }
        None
    }
}

fn read_u32(bytes: &mut &[u8]) -> Option<usize> {
    let number = bytes.split_off(..4)?;
    Some(u32::from_le_bytes(number.try_into().ok()?) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 130 icons, made by `iconPack.ts`: `Icon<n>` is a line of `n` pixels.
    const FIXTURE: &[u8] = include_bytes!("../../scripts/build/steps/iconPack.fixture.bin");

    #[test]
    fn finds_every_icon() {
        let icons = PackedIcons::read(FIXTURE).unwrap();
        for i in 0..130 {
            let expected = format!(r#"<svg viewBox="0 0 {i} {i}"><path d="M0 0h{i}"/></svg>"#);
            let svg = icons.svg(&format!("Icon{i}")).unwrap();
            assert_eq!(String::from_utf8(svg).unwrap(), expected);
        }
    }

    #[test]
    fn unknown_names_have_no_icon() {
        let icons = PackedIcons::read(FIXTURE).unwrap();
        for name in ["", "Icon", "Icon130", "Icon1000", "icon1", "Zzz"] {
            assert_eq!(icons.svg(name), None, "{name}");
        }
    }

    #[test]
    fn a_pack_that_is_not_complete_is_ignored() {
        assert!(PackedIcons::read(&[]).is_none());
        assert!(PackedIcons::read(b"OTHER FILE WITH MORE BYTES").is_none());
        assert!(PackedIcons::read(&FIXTURE[..FIXTURE.len() - 1]).is_none());
        assert!(PackedIcons::read(&FIXTURE[..30]).is_none());
    }

    #[test]
    fn icons_are_loaded_from_their_folder() {
        assert_eq!(icon_of_path("/icons/IoPower.svg"), Some("IoPower"));
        assert_eq!(icon_of_path("/icons/IoPower.png"), None);
        assert_eq!(icon_of_path("/svelte/weg/index.html"), None);
    }
}
