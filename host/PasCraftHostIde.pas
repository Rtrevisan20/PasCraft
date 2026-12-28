unit PasCraftHostIde;

{$mode objfpc}{$H+}
{$warn 4046 off} // o que falta aqui gera um erro que o registro dos pacotes trata

{
  As listas do diálogo "Novo" do Lazarus, que aqui não existem.

  Pacotes como o SQLdb acrescentam itens a elas antes de registrar os componentes. Só entra
  na compilação quando algum pacote usa a interface da IDE do Lazarus.
}

interface

implementation

uses
  Classes, NewItemIntf, ProjectIntf;

type
  TNoItems = class(TNewIDEItemCategories)
  public
    procedure Add(ACategory: TNewIDEItemCategory); override;
    procedure RegisterItem(const Paths: string; NewItem: TNewIDEItemTemplate); override;
  end;

  TNoFiles = class(TProjectFileDescriptors)
  public
    procedure RegisterFileDescriptor(FileDescriptor: TProjectFileDescriptor); override;
  end;

  TNoProjects = class(TProjectDescriptors)
  public
    procedure RegisterDescriptor(Descriptor: TProjectDescriptor); override;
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
  NewIDEItems := TNoItems.Create;
  ProjectFileDescriptors := TNoFiles.Create;
  ProjectDescriptors := TNoProjects.Create;

end.
