//! Model: o .res do programa, com o ícone, a versão e o manifesto do Windows.

use super::pascraft_settings::{Settings, VERSION_TEXTS};

const ICON: u16 = 3;
const GROUP_ICON: u16 = 14;
const VERSION: u16 = 16;
const MANIFEST: u16 = 24;

#[derive(Debug, Clone, PartialEq)]
pub enum Id {
    Number(u16),
    Name(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub kind: Id,
    pub name: Id,
    language: u16,
    flags: u16,
    pub data: Vec<u8>,
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn wide(text: &str) -> impl Iterator<Item = u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>().into_iter()
}

fn align(data: &mut Vec<u8>) {
    data.resize(data.len().next_multiple_of(4), 0);
}

impl Entry {
    fn new(kind: u16, name: Id, data: Vec<u8>) -> Self {
        Self { kind: Id::Number(kind), name, language: 0, flags: 0x1030, data }
    }

    fn is(&self, kind: u16) -> bool {
        self.kind == Id::Number(kind)
    }
}

/// None se o arquivo não é um .res inteiro.
pub fn parse(res: &[u8]) -> Option<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut at = 0;
    while at < res.len() {
        let (size, head) = (u32_at(res, at)?, u32_at(res, at + 4)?);
        let mut pos = at + 8;
        let mut id = || {
            if u16_at(res, pos)? == 0xFFFF {
                pos += 4;
                return u16_at(res, pos - 2).map(Id::Number);
            }
            let mut text = Vec::new();
            loop {
                let c = u16_at(res, pos)?;
                pos += 2;
                if c == 0 {
                    return Some(Id::Name(String::from_utf16_lossy(&text)));
                }
                text.push(c);
            }
        };
        let (kind, name) = (id()?, id()?);
        let rest = at + (pos - at).next_multiple_of(4);
        let (flags, language) = (u16_at(res, rest + 4)?, u16_at(res, rest + 6)?);
        let data = res.get(at.checked_add(head)?..at.checked_add(head)?.checked_add(size)?)?.to_vec();
        at = (at + head + size).next_multiple_of(4);
        // A entrada vazia do começo volta em `write`
        if kind != Id::Number(0) {
            entries.push(Entry { kind, name, language, flags, data });
        }
    }
    Some(entries)
}

pub fn write(entries: &[Entry]) -> Vec<u8> {
    let first = Entry { flags: 0, ..Entry::new(0, Id::Number(0), Vec::new()) };
    let mut res = Vec::new();
    for entry in [&first].into_iter().chain(entries) {
        let mut ids = Vec::new();
        for id in [&entry.kind, &entry.name] {
            match id {
                Id::Number(n) => ids.extend([0xFFFF, *n].into_iter().flat_map(u16::to_le_bytes)),
                Id::Name(name) => ids.extend(wide(name)),
            }
        }
        align(&mut ids);
        res.extend((entry.data.len() as u32).to_le_bytes());
        res.extend((ids.len() as u32 + 24).to_le_bytes());
        res.extend(ids);
        res.extend(0u32.to_le_bytes());
        res.extend(entry.flags.to_le_bytes());
        res.extend(entry.language.to_le_bytes());
        res.extend([0; 8]); // versão e características
        res.extend(&entry.data);
        align(&mut res);
    }
    res
}

/// Um .res vazio ou com o manifesto que liga os controles modernos do Windows.
pub fn project_resource(with_manifest: bool) -> Vec<u8> {
    let settings = Settings::read("");
    write(&with_manifest.then(|| manifest(&settings, "")).into_iter().collect::<Vec<_>>())
}

/// Troca o ícone, a versão e o manifesto. Os outros recursos do projeto ficam.
pub fn update(old: Vec<Entry>, settings: &Settings, lpi: &str, icon: Option<&[u8]>) -> Vec<Entry> {
    let main = Id::Name("MAINICON".into());
    let is_main = |e: &Entry| e.is(GROUP_ICON) && e.name == main;
    // As imagens do ícone antigo, que o grupo cita pelo número
    let used: Vec<Id> = old
        .iter()
        .filter(|e| is_main(e))
        .flat_map(|e| e.data.get(6..).unwrap_or_default().as_chunks::<14>().0)
        .map(|image| Id::Number(u16::from_le_bytes([image[12], image[13]])))
        .collect();
    let goes = |e: &Entry| {
        is_main(e) || e.is(ICON) && used.contains(&e.name) || e.is(VERSION) || e.is(MANIFEST)
    };
    let mut entries: Vec<Entry> = old.into_iter().filter(|e| !goes(e)).collect();
    if settings.manifest {
        entries.push(manifest(settings, lpi));
    }
    if settings.use_version {
        entries.push(version(settings, lpi));
    }
    if let Some(images) = icon.filter(|_| settings.has_icon).and_then(icon_images) {
        let mut group = Vec::new();
        for n in [0, 1, images.len() as u16] {
            group.extend(n.to_le_bytes());
        }
        let taken = |entries: &[Entry], id: u16| {
            entries.iter().any(|e| e.is(ICON) && e.name == Id::Number(id))
        };
        for (head, data) in images {
            let id = (1..).find(|id| !taken(&entries, *id)).unwrap_or(1);
            group.extend(&head[..8]);
            group.extend((data.len() as u32).to_le_bytes());
            group.extend(id.to_le_bytes());
            entries.push(Entry { flags: 0x1010, ..Entry::new(ICON, Id::Number(id), data.to_vec()) });
        }
        entries.push(Entry::new(GROUP_ICON, main, group));
    }
    entries
}

/// Cada imagem de um .ico: o cabeçalho e os dados dela.
fn icon_images(ico: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    if (u16_at(ico, 0)?, u16_at(ico, 2)?) != (0, 1) {
        return None;
    }
    let count = usize::from(u16_at(ico, 4)?);
    let image = |n: usize| {
        let head = ico.get(6 + n * 16..22 + n * 16)?;
        let (size, start) = (u32_at(head, 8)?, u32_at(head, 12)?);
        Some((head, ico.get(start..start.checked_add(size)?)?))
    };
    (0..count).map(image).collect()
}

fn manifest(settings: &Settings, lpi: &str) -> Entry {
    let get = |tag: &str| {
        let path = ["ProjectOptions", "General", "XPManifest", tag];
        super::pascraft_lpi::value(lpi, &path).filter(|v| !v.is_empty())
    };
    let xml = |text: String| super::pascraft_lpi::escape(&text);
    let flag = |tag: &str| get(tag).is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let name = xml(get("TextName").unwrap_or_else(|| "CompanyName.ProductName.AppName".into()));
    let description = xml(get("TextDesc").unwrap_or_else(|| "Your application description.".into()));
    let level = xml(settings.level.clone());
    let access = flag("UIAccess");
    // A opção "versão 2" usa também o campo novo; os Windows antigos leem o outro
    let (aware, awareness) = match settings.dpi.as_str() {
        "True/PM_V2" => ("True/PM", "\n   <dpiAwareness>PerMonitorV2, PerMonitor</dpiAwareness>"),
        dpi => (dpi, ""),
    };
    let aware = xml(aware.to_owned());
    let long = flag("LongPathAware");
    let utf8 = match flag("AnsiUTF8") {
        true => {
            "\n   <activeCodePage xmlns=\"http://schemas.microsoft.com/SMI/2019/WindowsSettings\">\
             UTF-8</activeCodePage>"
        }
        false => "",
    };
    let systems: String = [
        "e2011457-1546-43c5-a5fe-008deee3d3f0", // Vista
        "35138b9a-5d96-4fbd-8e2d-a2440225f93a", // 7
        "4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38", // 8
        "1f676c76-80e1-4239-95bb-83d0f6d0da78", // 8.1
        "8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a", // 10 e 11
    ]
    .map(|id| format!("   <supportedOS Id=\"{{{id}}}\"/>\n"))
    .concat();
    let text = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
 <assemblyIdentity version="1.0.0.0" processorArchitecture="*" name="{name}" type="win32"/>
 <description>{description}</description>
 <dependency>
  <dependentAssembly>
   <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly>
 </dependency>
 <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
  <security>
   <requestedPrivileges>
    <requestedExecutionLevel level="{level}" uiAccess="{access}"/>
   </requestedPrivileges>
  </security>
 </trustInfo>
 <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
  <application>
{systems}  </application>
 </compatibility>
 <asmv3:application xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <asmv3:windowsSettings xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">
   <dpiAware>{aware}</dpiAware>
  </asmv3:windowsSettings>
  <asmv3:windowsSettings xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">{awareness}
   <longPathAware>{long}</longPathAware>{utf8}
  </asmv3:windowsSettings>
 </asmv3:application>
</assembly>
"#
    );
    Entry::new(MANIFEST, Id::Number(1), text.into_bytes())
}

/// Um bloco de VS_VERSIONINFO: tamanho, tamanho do valor, tipo, nome, valor e filhos.
fn block(key: &str, text: bool, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut data = vec![0, 0];
    // O tamanho de um texto é contado em letras
    let length = if text { value.len() / 2 } else { value.len() };
    data.extend((length as u16).to_le_bytes());
    data.extend(u16::from(text).to_le_bytes());
    data.extend(wide(key));
    align(&mut data);
    data.extend(value);
    for child in children {
        align(&mut data);
        data.extend(child);
    }
    let size = (data.len() as u16).to_le_bytes();
    data[..2].copy_from_slice(&size);
    data
}

fn version(settings: &Settings, lpi: &str) -> Entry {
    let path = ["ProjectOptions", "VersionInfo"];
    let code = |tag: &str, default: &str| {
        let value = super::pascraft_lpi::value(lpi, &[path[0], path[1], tag]);
        let value = value.filter(|v| u16::from_str_radix(v, 16).is_ok() && v.len() == 4);
        value.unwrap_or_else(|| default.to_owned())
    };
    let (language, charset) = (code("Language", "0409"), code("CharSet", "04E4"));
    let number = |hex: &str| u16::from_str_radix(hex, 16).unwrap_or_default();

    let file = settings.version_text();
    let product = &settings.texts[1];
    let product = if product.trim().is_empty() { &file } else { product };
    // "2.1 beta" vira 2.1.0.0
    let mut parts = product.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty());
    let product_version: [u16; 4] =
        std::array::from_fn(|_| parts.next().and_then(|p| p.parse().ok()).unwrap_or(0));

    let on = |name: &str| {
        let value = super::pascraft_lpi::attribute(lpi, &[path[0], path[1], "Attributes"], name);
        value.is_some_and(|v| v.eq_ignore_ascii_case("true"))
    };
    let flags = [
        ("pvaDebug", 1u32),
        ("pvaPreRelease", 2),
        ("pvaPatched", 4),
        ("pvaPrivateBuild", 8),
        ("pvaSpecialBuild", 32),
    ];
    let flags = flags.iter().filter(|(name, _)| on(name)).map(|(_, bit)| bit).sum();

    let mut fixed = Vec::new();
    let pair = |high: u16, low: u16| u32::from(high) << 16 | u32::from(low);
    let v = settings.version;
    for value in [
        0xFEEF_04BD,
        0x0001_0000,
        pair(v[0], v[1]),
        pair(v[2], v[3]),
        pair(product_version[0], product_version[1]),
        pair(product_version[2], product_version[3]),
        0x3F,
        flags,
        4, // Windows de 32 e 64 bits
        1, // um programa
        0,
        0,
        0,
    ] {
        fixed.extend(value.to_le_bytes());
    }
    let string = |key: &str, text: &str| block(key, true, &wide(text).collect::<Vec<_>>(), &[]);
    let mut strings = vec![string("FileVersion", &file)];
    for (index, (key, _)) in VERSION_TEXTS.iter().enumerate() {
        let text = if *key == "ProductVersion" { product } else { &settings.texts[index] };
        if !text.is_empty() {
            strings.push(string(key, text));
        }
    }
    let table = block(&format!("{language}{charset}"), true, &[], &strings);
    let translation: Vec<u8> =
        [number(&language), number(&charset)].into_iter().flat_map(u16::to_le_bytes).collect();
    let data = block("VS_VERSION_INFO", false, &fixed, &[
        block("StringFileInfo", true, &[], &[table]),
        block("VarFileInfo", true, &[], &[block("Translation", false, &translation, &[])]),
    ]);
    Entry::new(VERSION, Id::Number(1), data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_its_own_resources() {
        let own = Entry { language: 0x416, ..Entry::new(10, Id::Name("DADOS".into()), vec![1, 2, 3]) };
        let cursor = Entry::new(ICON, Id::Number(1), vec![9]);
        let res = write(&[own.clone(), cursor.clone()]);
        assert_eq!(parse(&res), Some(vec![own.clone(), cursor.clone()]));
        assert_eq!(parse(&res[..res.len() - 9]), None);

        let mut ico = vec![0, 0, 1, 0, 2, 0];
        for (size, start) in [(4u32, 38u32), (2, 42)] {
            ico.extend([16, 16, 0, 0, 1, 0, 32, 0]);
            ico.extend(size.to_le_bytes());
            ico.extend(start.to_le_bytes());
        }
        ico.extend([1, 2, 3, 4, 5, 6]);
        let mut settings = Settings { has_icon: true, manifest: true, use_version: true, ..Settings::read("") };
        let old = vec![own.clone(), cursor.clone()];
        let new = update(old, &settings, "", Some(&ico));
        assert_eq!(new[..2], [own.clone(), cursor.clone()]);
        assert_eq!(new.len(), 2 + 1 + 1 + 3);
        assert_eq!((new[4].name.clone(), new[5].data.clone()), (Id::Number(2), vec![5, 6]));
        // De novo dá o mesmo; desligar tudo devolve só os recursos da pessoa
        assert_eq!(update(new.clone(), &settings, "", Some(&ico)), new);
        (settings.has_icon, settings.manifest, settings.use_version) = (false, false, false);
        assert_eq!(update(new, &settings, "", Some(&ico)), [own, cursor]);
    }
}
