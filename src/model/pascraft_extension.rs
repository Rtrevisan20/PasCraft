//! Model: os projetos que estendem a IDE: um pacote de componentes ou um plugin.

use std::path::{Path, PathBuf};

use super::pascraft_lpi::escape;
use super::pascraft_plugin_api::Manifest;
use super::pascraft_project::{Project, attribute, items, parse_xml};
use super::pascraft_project_list::same_path;

/// A unit que os plugins em Pascal usam.
pub const PLUGIN_LIBRARY: &str = include_str!("../../plugins/PasCraftPlugin.pas");
/// A pasta do programa que experimenta o pacote, dentro da dele.
pub const TEST_FOLDER: &str = "teste";

/// O que o projeto aberto acrescenta à IDE.
#[derive(Debug, Clone, PartialEq)]
pub enum Extension {
    /// O .lpk.
    Package(PathBuf),
    /// O plugin.json.
    Plugin(PathBuf),
}

/// Um projeto comum, que só usa pacotes, não é uma extensão.
pub fn extension_of(project: &Project) -> Option<Extension> {
    let folder = project.folder();
    let manifest = folder.join("plugin.json");
    if let Ok(plugin) = Manifest::load(&manifest)
        && same_path(&folder.join(plugin.program), &project.main)
    {
        return Some(Extension::Plugin(manifest));
    }
    // O pacote fica na pasta de cima da do programa de teste
    let parent = folder.parent()?;
    let files = project.packages.iter().filter_map(|(_, file)| file.as_ref());
    let own = files.filter_map(|file| {
        let clean = parent.join(file.file_name()?);
        (same_path(&clean, file) && clean.is_file()).then_some(clean)
    });
    own.into_iter().next().map(Extension::Package)
}

pub fn control_unit(name: &str) -> String {
    format!("{name}Controls")
}

pub fn register_unit(name: &str) -> String {
    format!("{name}Reg")
}

pub fn package_xml(name: &str) -> String {
    let (controls, register) = (control_unit(name), register_unit(name));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<CONFIG>
  <Package Version="5">
    <Name Value="{name}"/>
    <Type Value="RunAndDesignTime"/>
    <CompilerOptions>
      <Version Value="11"/>
      <SearchPaths>
        <UnitOutputDirectory Value="lib/$(TargetCPU)-$(TargetOS)"/>
      </SearchPaths>
    </CompilerOptions>
    <Description Value="Componentes {name}"/>
    <Version Minor="1"/>
    <Files>
      <Item>
        <Filename Value="{controls}.pas"/>
        <UnitName Value="{controls}"/>
      </Item>
      <Item>
        <Filename Value="{register}.pas"/>
        <HasRegisterProc Value="True"/>
        <UnitName Value="{register}"/>
      </Item>
    </Files>
    <RequiredPkgs>
      <Item>
        <PackageName Value="LCL"/>
      </Item>
    </RequiredPkgs>
    <UsageOptions>
      <UnitPath Value="$(PkgOutDir)"/>
    </UsageOptions>
  </Package>
</CONFIG>
"#
    )
}

pub fn control_source(name: &str) -> String {
    r#"unit @Controls;

{$mode objfpc}{$H+}

{ Um componente de exemplo: um retângulo de cantos redondos com um texto.
  Mude, troque o nome ou crie outros a partir dele. }

interface

uses
  Classes, Types, Controls, Graphics;

type
  T@Label = class(TGraphicControl)
  private
    FRadius: Integer;
    procedure SetRadius(AValue: Integer);
  protected
    class function GetControlClassDefaultSize: TSize; override;
    procedure Paint; override;
    procedure TextChanged; override;
  public
    constructor Create(AOwner: TComponent); override;
  published
    { O que está aqui aparece no Inspetor }
    property Align;
    property Anchors;
    property Caption;
    property Color;
    property Font;
    property ShowHint;
    property Visible;
    property OnClick;
    property OnMouseDown;
    property OnMouseMove;
    property OnMouseUp;
    property Radius: Integer read FRadius write SetRadius default 12;
  end;

implementation

constructor T@Label.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  FRadius := 12;
  Color := $00B0602A;
  Font.Color := clWhite;
  with GetControlClassDefaultSize do
    SetInitialBounds(0, 0, cx, cy);
end;

class function T@Label.GetControlClassDefaultSize: TSize;
begin
  Result := Size(160, 40);
end;

procedure T@Label.SetRadius(AValue: Integer);
begin
  if FRadius = AValue then
    Exit;
  FRadius := AValue;
  Invalidate;
end;

procedure T@Label.TextChanged;
begin
  inherited TextChanged;
  Invalidate;
end;

procedure T@Label.Paint;
var
  TextSize: TSize;
begin
  Canvas.Brush.Color := Color;
  Canvas.Pen.Color := Color;
  Canvas.RoundRect(0, 0, Width, Height, FRadius, FRadius);
  Canvas.Brush.Style := bsClear;
  Canvas.Font := Font;
  TextSize := Canvas.TextExtent(Caption);
  Canvas.TextOut((Width - TextSize.cx) div 2, (Height - TextSize.cy) div 2, Caption);
  inherited Paint;
end;

end.
"#
    .replace('@', name)
}

pub fn register_source(name: &str) -> String {
    r#"unit @Reg;

{$mode objfpc}{$H+}

{ Põe os componentes na paleta. Um componente novo entra na lista de RegisterComponents. }

interface

procedure Register;

implementation

uses
  Classes, @Controls;

procedure Register;
begin
  RegisterComponents('@', [T@Label]);
end;

end.
"#
    .replace('@', name)
}

/// O formulário de teste cria o componente pelo código: abre mesmo sem o pacote instalado.
pub fn test_form_source(name: &str) -> String {
    r#"unit Unit1;

{$mode objfpc}{$H+}

{ Experimenta os componentes do pacote sem precisar instalar }

interface

uses
  Classes, SysUtils, Forms, Controls, Graphics, Dialogs, @Controls;

type
  TForm1 = class(TForm)
    procedure FormCreate(Sender: TObject);
  private

  public

  end;

var
  Form1: TForm1;

implementation

{$R *.lfm}

procedure TForm1.FormCreate(Sender: TObject);
var
  Sample: T@Label;
begin
  Sample := T@Label.Create(Self);
  Sample.Parent := Self;
  Sample.SetBounds(24, 24, 200, 48);
  Sample.Caption := '@';
end;

end.
"#
    .replace('@', name)
}

pub fn plugin_source(name: &str) -> String {
    r#"program @;

{$mode objfpc}{$H+}

{ Um plugin do PasCraft. F9 compila e instala na IDE; os comandos aparecem no menu Ferramentas.
  Veja em PasCraftPlugin.pas tudo o que um plugin pode fazer. }

uses
  SysUtils, PasCraftPlugin;

{ Troca a seleção ou, sem uma, escreve no cursor }
procedure InsertDate(const AContext: TPasCraftContext);
begin
  ReplaceSelection(FormatDateTime('dd"/"mm"/"yyyy', Now));
end;

procedure ShowPlace(const AContext: TPasCraftContext);
begin
  ShowStatus(Format('Linha %d de %s', [AContext.Line, ExtractFileName(AContext.FileName)]));
end;

begin
  AddCommand('Escrever a data de hoje', @InsertDate);
  AddCommand('Mostrar onde estou', @ShowPlace);
  RunPlugin;
end.
"#
    .replace("program @;", &format!("program {name};"))
}

pub fn plugin_manifest(name: &str) -> String {
    let program = format!("{name}.lpr");
    format!(
        "{{\n  \"name\": \"{name}\",\n  \"description\": \"Descreva aqui o que o plugin faz.\",\n  \
         \"program\": \"{program}\"\n}}\n"
    )
}

// ---- a lista de units do .lpk ----

fn listed(text: &str, folder: &Path, unit: &Path) -> Option<std::ops::Range<usize>> {
    let xml = parse_xml(text).ok()?;
    let skip = text.len() - text.trim_start_matches('\u{feff}').len();
    let mine = |file: String| same_path(&folder.join(file), unit);
    let files = items(&xml, &["Package", "Files"]);
    let item = files.into_iter().find(|i| attribute(*i, "Filename").is_some_and(mine))?;
    Some(skip + item.range().start..skip + item.range().end)
}

/// Põe uma unit no pacote. None: não há o que mudar, ou o arquivo é de um formato antigo.
pub fn add_to_package(text: &str, folder: &Path, unit: &Path, name: &str) -> Option<String> {
    if listed(text, folder, unit).is_some() {
        return None;
    }
    let start = text.find("<Files>")?;
    let end = start + text[start..].find("</Files>")?;
    let at = text[..end].rfind('\n')? + 1;
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let file = escape(&unit.file_name()?.to_string_lossy());
    let name = escape(name);
    let item = format!(
        "      <Item>{line}        <Filename Value=\"{file}\"/>{line}        \
         <UnitName Value=\"{name}\"/>{line}      </Item>{line}"
    );
    Some(format!("{}{item}{}", &text[..at], &text[at..]))
}

pub fn remove_from_package(text: &str, folder: &Path, unit: &Path) -> Option<String> {
    let range = listed(text, folder, unit)?;
    // A linha inteira, com o recuo
    let start = text[..range.start].rfind('\n').map_or(range.start, |at| at + 1);
    let end = text[range.end..].find('\n').map_or(range.end, |at| range.end + at + 1);
    Some(format!("{}{}", &text[..start], &text[end..]))
}

/// Troca o nome de uma unit, sem perder o que mais o pacote diz dela.
pub fn rename_in_package(text: &str, folder: &Path, unit: &Path, new: &Path) -> Option<String> {
    let range = listed(text, folder, unit)?;
    let (old_file, new_file) = (unit.file_name()?.to_str()?, new.file_name()?.to_str()?);
    let (old, new) = (unit.file_stem()?.to_str()?, new.file_stem()?.to_str()?);
    let mut item = text[range.clone()].to_owned();
    for (tag, from, to) in [("Filename", old_file, new_file), ("UnitName", old, new)] {
        let head = format!("<{tag} Value=\"");
        let Some(start) = item.find(&head).map(|at| at + head.len()) else { continue };
        let end = start + item[start..].find('"')?;
        // O arquivo pode estar em uma subpasta
        let keep = end.checked_sub(escape(from).len()).filter(|at| *at >= start)?;
        item.replace_range(keep..end, &escape(to));
    }
    Some(format!("{}{item}{}", &text[..range.start], &text[range.end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_the_list_of_a_package() {
        let folder = Path::new(r"C:\p");
        let text = package_xml("Meu").replace('\n', "\r\n");
        let unit = folder.join("extra.pas");
        let added = add_to_package(&text, folder, &unit, "Extra").unwrap();
        assert_eq!(add_to_package(&added, folder, &unit, "Extra"), None);
        assert!(added.contains("<Filename Value=\"extra.pas\"/>\r\n        <UnitName Value=\"Extra\"/>"));
        assert_eq!(remove_from_package(&added, folder, &unit).unwrap(), text);

        let (old, new) = (folder.join("MeuReg.pas"), folder.join("Registro.pas"));
        let renamed = rename_in_package(&text, folder, &old, &new).unwrap();
        assert_eq!(renamed, text.replace("MeuReg", "Registro"));
        assert_eq!(rename_in_package(&renamed, folder, &old, &new), None);
    }
}
