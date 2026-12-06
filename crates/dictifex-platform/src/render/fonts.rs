//! Copied from imperifex 377ed9d (crates/imperifex-platform/src/text/embedded.rs), adapted: the
//! files are Dictifex's (Saira Condensed and the cut Lucide) and the factory is the one that
//! `Fonts` holds.
//!
//! The fonts the program carries, loaded from memory as a collection only this program sees: they
//! are never installed (V3).

use windows::core::{IUnknown, Interface};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory5, IDWriteFontCollection, IDWriteInMemoryFontFileLoader,
};

/// The family of the interface's words; Windows groups the files of Saira Condensed under it.
pub const WORDS: &str = "Saira";
/// The family of the icons.
pub const ICONS: &str = "lucide";

const FILES: [&[u8]; 5] = [
    include_bytes!("../../assets/fonts/SairaCondensed-Medium.ttf"),
    include_bytes!("../../assets/fonts/SairaCondensed-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/SairaCondensed-Bold.ttf"),
    include_bytes!("../../assets/fonts/SairaCondensed-ExtraBold.ttf"),
    include_bytes!("../../assets/fonts/lucide.ttf"),
];

fn failed(call: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |error| format!("{call}: {error}")
}

/// The collection, and the loader its files are read with, which is taken back from the factory
/// when this goes.
pub struct Embedded {
    pub collection: IDWriteFontCollection,
    factory: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
}

impl Embedded {
    pub fn load(factory: &IDWriteFactory5) -> Result<Self, String> {
        // SAFETY: a plain call on a live factory.
        let loader = unsafe { factory.CreateInMemoryFontFileLoader() }
            .map_err(failed("CreateInMemoryFontFileLoader"))?;
        // SAFETY: the loader is alive and is taken back before it goes.
        unsafe { factory.RegisterFontFileLoader(&loader) }
            .map_err(failed("RegisterFontFileLoader"))?;
        match collection(factory, &loader) {
            Ok(collection) => Ok(Self {
                collection,
                factory: factory.clone(),
                loader,
            }),
            Err(error) => {
                unregister(factory, &loader);
                Err(error)
            }
        }
    }
}

impl Drop for Embedded {
    fn drop(&mut self) {
        unregister(&self.factory, &self.loader);
    }
}

fn unregister(factory: &IDWriteFactory5, loader: &IDWriteInMemoryFontFileLoader) {
    // SAFETY: the loader registered with this factory.
    if let Err(error) = unsafe { factory.UnregisterFontFileLoader(loader) } {
        dictifex_domain::log_warn!("UnregisterFontFileLoader: {error}");
    }
}

fn collection(
    factory: &IDWriteFactory5,
    loader: &IDWriteInMemoryFontFileLoader,
) -> Result<IDWriteFontCollection, String> {
    // SAFETY: a plain call on a live factory.
    let builder =
        unsafe { factory.CreateFontSetBuilder() }.map_err(failed("CreateFontSetBuilder"))?;
    for bytes in FILES {
        let length = u32::try_from(bytes.len()).map_err(|_| "a font is too large".to_string())?;
        // SAFETY: the bytes are static, so they outlive the file that points at them, and
        // `length` is theirs.
        let file = unsafe {
            loader.CreateInMemoryFontFileReference(
                factory,
                bytes.as_ptr().cast(),
                length,
                None::<&IUnknown>,
            )
        }
        .map_err(failed("CreateInMemoryFontFileReference"))?;
        // SAFETY: the file is alive through the call.
        unsafe { builder.AddFontFile(&file) }.map_err(failed("AddFontFile"))?;
    }
    // SAFETY: a plain call on a live builder.
    let set = unsafe { builder.CreateFontSet() }.map_err(failed("CreateFontSet"))?;
    // SAFETY: the set is alive through the call.
    let collection = unsafe { factory.CreateFontCollectionFromFontSet(&set) }
        .map_err(failed("CreateFontCollectionFromFontSet"))?;
    collection.cast().map_err(failed("IDWriteFontCollection"))
}
