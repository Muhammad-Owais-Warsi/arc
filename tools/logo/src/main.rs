use std::fs;
use std::path::{Path, PathBuf};

use resvg::{tiny_skia, usvg};

const ICON_SIZES: [u32; 7] = [256, 128, 64, 48, 32, 24, 16];
const SMALL_BELOW: u32 = 32;
const FULL: u32 = 1024;

fn main() {
    let mut folders = std::env::args().skip(1).map(PathBuf::from);
    let logo = folders.next().expect("the logo folder");
    let build = folders.next().expect("the build folder");

    write_png(&logo.join("app-icon.png"), &draw(&logo.join("app-icon.svg"), FULL), false);
    write_png(&logo.join("app-icon-dark.png"), &draw(&logo.join("app-icon-dark.svg"), FULL), false);
    write_png(&logo.join("app-icon-dev.png"), &draw(&logo.join("app-icon-dev.svg"), FULL), false);
    write_png(&logo.join("mark-white.png"), &draw(&logo.join("mark-white.svg"), FULL), false);
    write_png(&logo.join("mark-black.png"), &draw(&logo.join("mark-black.svg"), FULL), false);
    write_png(&logo.join("mark-blue.png"), &draw(&logo.join("mark-blue.svg"), FULL), false);
    write_png(&logo.join("arc.png"), &draw(&build.join("mark-on-black.svg"), FULL), true);

    write_windows_icon(&logo.join("arc.ico"), &logo.join("app-icon.svg"), &build.join("app-icon-small.svg"));
    write_windows_icon(&logo.join("arc-dev.ico"), &logo.join("app-icon-dev.svg"), &build.join("app-icon-dev-small.svg"));
}

fn draw(svg: &Path, size: u32) -> tiny_skia::Pixmap {
    let text = fs::read(svg).unwrap_or_else(|err| panic!("{}: {err}", svg.display()));
    let tree = usvg::Tree::from_data(&text, &usvg::Options::default()).expect("the SVG is valid");
    let scale = size as f32 / tree.size().width().max(tree.size().height());
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("a non-empty picture");
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap
}

fn encode_png(pixmap: &tiny_skia::Pixmap, opaque: bool) -> Vec<u8> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let pixels: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let colour = pixel.demultiply();
            let rgba = [colour.red(), colour.green(), colour.blue(), colour.alpha()];
            if opaque { rgba[..3].to_vec() } else { rgba.to_vec() }
        })
        .collect();
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(if opaque { png::ColorType::Rgb } else { png::ColorType::Rgba });
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Best);
    let mut writer = encoder.write_header().expect("the PNG header is written");
    writer.write_image_data(&pixels).expect("the PNG pixels are written");
    writer.finish().expect("the PNG is finished");
    bytes
}

fn write_png(path: &Path, pixmap: &tiny_skia::Pixmap, opaque: bool) {
    fs::write(path, encode_png(pixmap, opaque)).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
}

fn write_windows_icon(path: &Path, large: &Path, small: &Path) {
    let images = ICON_SIZES.map(|size| {
        let source = if size < SMALL_BELOW { small } else { large };
        encode_png(&draw(source, size), false)
    });
    fs::write(path, windows_icon(&images)).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
}

fn windows_icon(images: &[Vec<u8>]) -> Vec<u8> {
    let header_size = 6 + 16 * images.len();
    let mut file = vec![0, 0, 1, 0];
    file.extend((images.len() as u16).to_le_bytes());
    let mut offset = header_size;
    for (image, size) in images.iter().zip(ICON_SIZES) {
        let side = if size >= 256 { 0 } else { size as u8 };
        file.extend([side, side, 0, 0]);
        file.extend(1u16.to_le_bytes());
        file.extend(32u16.to_le_bytes());
        file.extend((image.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    for image in images {
        file.extend(image);
    }
    file
}
