//! Model: o ícone do programa. Uma imagem vira um .ico com os tamanhos que o Windows usa.

use std::sync::LazyLock;

use image::codecs::png::PngEncoder;
use image::imageops::{FilterType, overlay, resize};
use image::{ExtendedColorType, ImageEncoder, ImageFormat, RgbaImage};

const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

static DEFAULT_ICON: LazyLock<Vec<u8>> = LazyLock::new(|| {
    to_ico(include_bytes!("../../imagens/icone/pascraft.ico")).expect("ícone válido")
});

/// O ícone do PasCraft, que os projetos usam até alguém escolher outro.
pub fn default_icon() -> &'static [u8] {
    &DEFAULT_ICON
}

fn read(data: &[u8]) -> Result<RgbaImage, String> {
    let image = image::load_from_memory(data);
    image.map(|i| i.to_rgba8()).map_err(|_| "Este arquivo não é uma imagem .ico, .png ou .bmp.".into())
}

/// Os pontos em RGBA e o lado, para mostrar na tela.
pub fn preview(data: &[u8]) -> Option<(usize, Vec<u8>)> {
    let image = resize(&square(&read(data).ok()?), 64, 64, FilterType::Lanczos3);
    Some((64, image.into_raw()))
}

/// Um .ico só muda se a LCL não souber ler; outra imagem é reduzida para cada tamanho.
pub fn to_ico(data: &[u8]) -> Result<Vec<u8>, String> {
    let image = read(data)?;
    if image::guess_format(data).is_ok_and(|f| f == ImageFormat::Ico) {
        return Ok(for_lcl(data).unwrap_or_else(|| data.to_vec()));
    }
    let image = square(&image);
    // Aumentar só deixaria a imagem borrada; o menor tamanho sempre entra
    let sizes: Vec<u32> = SIZES.into_iter().filter(|s| *s == 16 || *s <= image.width()).collect();
    let mut frames = Vec::new();
    for size in &sizes {
        let small = resize(&image, *size, *size, FilterType::Lanczos3);
        frames.push(if *size == 256 { png(&small)? } else { bitmap(&small) });
    }
    Ok(join(sizes.into_iter().zip(frames).collect()))
}

/// Os quadros de um .ico, com o lado de cada um. None: o arquivo está quebrado.
fn frames(ico: &[u8]) -> Option<Vec<(u32, Vec<u8>)>> {
    let count = u16::from_le_bytes(ico.get(4..6)?.try_into().ok()?);
    let entry = |index: usize| {
        let entry = ico.get(6 + 16 * index..22 + 16 * index)?;
        let number = |at: usize| Some(u32::from_le_bytes(entry[at..at + 4].try_into().ok()?) as usize);
        let (size, start) = (number(8)?, number(12)?);
        let side = if entry[0] == 0 { 256 } else { entry[0].into() };
        Some((side, ico.get(start..start.checked_add(size)?)?.to_vec()))
    };
    (0..count.into()).map(entry).collect()
}

/// A LCL só lê PNG no quadro de 256: com um menor em PNG, o programa fecha ao iniciar.
fn for_lcl(ico: &[u8]) -> Option<Vec<u8>> {
    let mut frames = frames(ico)?;
    let is_png = |(side, data): &(u32, Vec<u8>)| *side < 256 && data.starts_with(b"\x89PNG");
    if !frames.iter().any(is_png) {
        return None;
    }
    // O cabeçalho novo diz 32 bits: os quadros com menos cores saem, e o Windows não sente falta
    frames.retain(|(_, data)| data.starts_with(b"\x89PNG") || data.get(14) == Some(&32));
    for frame in &mut frames {
        if is_png(frame) {
            frame.1 = bitmap(&image::load_from_memory(&frame.1).ok()?.into_rgba8());
        }
    }
    Some(join(frames))
}

fn join(frames: Vec<(u32, Vec<u8>)>) -> Vec<u8> {
    let mut ico: Vec<u8> = [0, 1, frames.len() as u16].into_iter().flat_map(u16::to_le_bytes).collect();
    let mut start = 6 + 16 * frames.len() as u32;
    for (size, frame) in &frames {
        let side = *size as u8; // 256 é escrito como 0
        ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
        ico.extend((frame.len() as u32).to_le_bytes());
        ico.extend(start.to_le_bytes());
        start += frame.len() as u32;
    }
    ico.extend(frames.into_iter().flat_map(|(_, frame)| frame));
    ico
}

/// Completa com transparência, sem cortar nem esticar.
fn square(image: &RgbaImage) -> RgbaImage {
    let side = image.width().max(image.height());
    let mut result = RgbaImage::new(side, side);
    let (x, y) = ((side - image.width()) / 2, (side - image.height()) / 2);
    overlay(&mut result, image, x.into(), y.into());
    result
}

fn png(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    PngEncoder::new(&mut data)
        .write_image(image, image.width(), image.height(), ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(data)
}

/// O formato antigo, que todo programa lê: os pontos de baixo para cima e uma máscara.
fn bitmap(image: &RgbaImage) -> Vec<u8> {
    let side = image.width();
    let mut data = Vec::new();
    data.extend(40u32.to_le_bytes());
    data.extend(side.to_le_bytes());
    data.extend((side * 2).to_le_bytes());
    data.extend([1, 0, 32, 0]);
    data.extend([0; 24]);
    for row in image.rows().rev() {
        data.extend(row.flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    let width = (side as usize).div_ceil(32) * 4;
    for row in image.rows().rev() {
        let mut mask = vec![0u8; width];
        for (x, _) in row.enumerate().filter(|(_, p)| p[3] == 0) {
            mask[x / 8] |= 0x80 >> (x % 8);
        }
        data.extend(mask);
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_frames_are_bitmaps() {
        let frames = frames(default_icon()).unwrap();
        assert!(frames.len() > 4);
        for (side, data) in &frames {
            assert_eq!(data.starts_with(b"\x89PNG"), *side == 256, "{side}");
        }
        assert!(preview(default_icon()).is_some());
        assert_eq!(to_ico(default_icon()).unwrap(), default_icon(), "um ícone bom não muda");
    }

    #[test]
    fn a_picture_becomes_an_icon() {
        let picture = RgbaImage::from_fn(300, 150, |x, _| image::Rgba([200, 10, (x % 5) as u8, 255]));
        let data = png(&picture).unwrap();
        let ico = to_ico(&data).unwrap();
        assert_eq!(ico[..6], [0, 0, 1, 0, 6, 0]);
        let largest = read(&ico).unwrap();
        assert_eq!((largest.width(), largest.height()), (256, 256));
        // As faixas de cima e de baixo são transparentes, e o meio não
        assert_eq!((largest.get_pixel(128, 3)[3], largest.get_pixel(128, 128)[3]), (0, 255));
        assert_eq!(to_ico(&ico).unwrap(), ico, "um .ico não muda");
        let small = image::load_from_memory(&to_ico(&png(&RgbaImage::new(20, 20)).unwrap()).unwrap());
        assert_eq!(small.unwrap().width(), 16);
        assert!(to_ico(b"nada").is_err() && preview(b"nada").is_none());
        assert_eq!(preview(&ico).unwrap().1.len(), 64 * 64 * 4);
    }
}
