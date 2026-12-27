//! Which product and version an installer file contains, as it says itself.

mod msi;
mod pe;

use std::path::Path;

use crate::context::Scan;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub name: String,
    pub version: String,
}

impl Product {
    fn new(name: String, version: String) -> Option<Self> {
        let product = Self { name: name.trim().to_owned(), version: version.trim().to_owned() };
        (!product.name.is_empty() && !product.version.is_empty()).then_some(product)
    }
}

/// `None` if the file is no installer, says nothing, or must not be opened.
pub fn of_file(scan: &Scan, path: &Path) -> Option<Product> {
    let extension = path.extension()?;
    if extension.eq_ignore_ascii_case("exe") {
        pe::product(scan.open(path)?)
    } else if extension.eq_ignore_ascii_case("msi") {
        msi::product(scan.open(path)?)
    } else {
        None
    }
}

#[cfg(test)]
pub use pe::tests::program;
