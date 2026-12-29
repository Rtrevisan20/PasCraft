unit PasCraftHostIde;

{$mode objfpc}{$H+}
{$warn 4046 off} // o que falta aqui gera um erro que o registro dos pacotes trata

{
  O que os pacotes esperam da IDE do Lazarus, que aqui não existe.

  Pacotes como o SQLdb acrescentam itens às listas do diálogo "Novo" antes de registrar os
  componentes, e o DBF pergunta a pasta do programa às macros. Só entra
  na compilação quando algum pacote usa a interface da IDE do Lazarus.
}

interface

implementation

uses
  Classes, MacroIntf, NewItemIntf, ProjectIntf;

type
  TNoItems = class(TNewIDEItemCategories)
  public
    procedure Add(ACategory: TNewIDEItemCategory); override;
    procedure RegisterItem(const Paths: string; NewItem: TNewIDEItemTemplate); override;
  end;

  TNoMacros = class(TIDEMacros)
  public
    function StrHasMacros(const s: string): boolean; override;
    function SubstituteMacros(var s: string): boolean; override;
    function IsMacro(const Name: string): boolean; override;
  end;

  TNoFiles = class(TProjectFileDescriptors)
  public
    procedure RegisterFileDescriptor(FileDescriptor: TProjectFileDescriptor); override;
  end;

  TNoProjects = class(TProjectDescriptors)
  public
    procedure RegisterDescriptor(Descriptor: TProjectDescriptor); override;
  end;

{ Sem projeto aberto, nenhuma macro tem valor }
function TNoMacros.StrHasMacros(const s: string): boolean;
begin
  Result := Pos('$', s) > 0;
end;

function TNoMacros.SubstituteMacros(var s: string): boolean;
begin
  Result := not StrHasMacros(s);
  if not Result then
    s := '';
end;

function TNoMacros.IsMacro(const Name: string): boolean;
begin
  Result := False;
end;

procedure TNoItems.Add(ACategory: TNewIDEItemCategory);
begin
end;

procedure TNoItems.RegisterItem(const Paths: string; NewItem: TNewIDEItemTemplate);
begin
end;

procedure TNoFiles.RegisterFileDescriptor(FileDescriptor: TProjectFileDescriptor);
begin
end;

procedure TNoProjects.RegisterDescriptor(Descriptor: TProjectDescriptor);
begin
end;

initialization
  IDEMacros := TNoMacros.Create;
  NewIDEItems := TNoItems.Create;
  ProjectFileDescriptors := TNoFiles.Create;
  ProjectDescriptors := TNoProjects.Create;

end.
