unit PasCraftHostForm;

{$mode objfpc}{$H+}

{
  Model: o formulário em edição.

  Lê e grava .lfm, cria componentes e muda propriedades. Os eventos (OnClick = ...)
  apontam para métodos que não existem neste processo, então são guardados pelo nome e
  devolvidos na gravação.
}

interface

uses
  Classes, SysUtils, StrUtils, Math, Types, TypInfo, Controls, StdCtrls, ComCtrls, Menus, ActnList, Forms,
  Graphics, LResources, LCLProc, LCLVersion, fpjson, DB, PasCraftHostForeign;

type
  EPasCraftHost = class(Exception);

  // Só para poder ligar o modo de design, que é protegido
  TPasCraftDesignForm = class(TForm)
  public
    procedure EnableDesignMode;
    procedure MarkInherited;
  end;

  // Um data module que não está na tela: os componentes dele servem para este formulário
  TPasCraftDesignModule = class(TDataModule)
  public
    procedure EnableDesignMode;
  end;

  TPasCraftFormModel = class
  private
    FForm: TPasCraftDesignForm;
    FFormClass: String;
    // Do que o formulário herda no código, se não for um TForm: o LMX não usa a LCL
    FBase: TClass;
    // O que está na tela é um data module. O formulário só mostra os ícones dele
    FModule: Boolean;
    // As linhas do .lfm que um TDataModule tem e um formulário não, como HorizontalOffset
    FModuleProps: TStringList;
    // Os outros data modules do projeto, e o texto de que foram feitos
    FLinks: TFPList;
    FLinksText: String;
    FEvents: TStringList;
    // Só com o que vem dos formulários de origem. nil se este não é herdado
    FAncestor: TPasCraftDesignForm;
    FAncestorEvents: TStringList;
    FReading: TStringList;
    FWarning: String;
    function EventKey(AInstance: TPersistent; const AProp: String): String;
    procedure ReadMethod(Reader: TReader; Instance: TPersistent; PropInfo: PPropInfo;
      const TheMethodName: string; var Handled: Boolean);
    procedure WriteMethod(Writer: TWriter; Instance: TPersistent; PropInfo: PPropInfo;
      const MethodValue, DefMethodValue: TMethod; var Handled: Boolean);
    procedure CreateForm;
    function ReadLfm(ARoot: TComponent; AEvents: TStringList; const ALfm: String): String;
    function TakeModuleProps(const ALfm: String; AProps: TStringList): String;
    function PutModuleProps(const ALfm: String): String;
    function ReadLinks(AModules: TJSONArray): TFPList;
    procedure WarnLostLinks(const ALfm: String);
    function PathOf(AComponent: TComponent): String;
    procedure PlaceForm(AContainer: TWinControl);
    procedure ForgetEvents(AInstance: TPersistent);
    procedure DeleteComponent(AComponent: TComponent);
    procedure ReparentControl(AControl, AParent: TComponent);
    function UniqueName(const AClass: String): String;
    procedure Resolve(const AName, AProp: String; out AInstance: TPersistent;
      out AInfo: PPropInfo);
    procedure SetOne(const AName, AProp, AValue: String);
    procedure SetValue(const AProp, AValue: String; AInstance: TPersistent; AInfo: PPropInfo);
    function FieldsToJSON(ATable: TDataSet): TJSONArray;
    procedure OpenTable(ATable: TDataSet);
    procedure RenameFields(ATable: TDataSet; const AOld: String);
    procedure SetObject(AInstance: TPersistent; AInfo: PPropInfo; const AValue: String);
    function ObjectKind(AInstance: TPersistent; AInfo: PPropInfo; out AValue: String;
      out AOptions: TJSONArray): String;
    function PropToJSON(AInstance: TPersistent; AInfo: PPropInfo;
      const APath: String): TJSONObject;
    procedure AddProps(AInstance: TPersistent; const APath: String; ADepth: Integer;
      AList: TJSONArray);
    function CommonProps(const ANames: array of String): TJSONArray;
  public
    constructor Create;
    destructor Destroy; override;
    procedure NewForm(AContainer: TWinControl);
    procedure SetBase(const AClass: String);
    procedure Load(AContainer: TWinControl; const ALfm: String; AAncestors, AModules: TJSONArray);
    function Save: String;
    function Find(const AName: String): TComponent;
    function Add(const AClass, AParent: String; ALeft, ATop: Integer): String;
    procedure Delete(const AName: String);
    procedure Move(const AName: String; ALeft, ATop, AWidth, AHeight: Integer);
    { Põe componentes dentro de outro, ou direto no formulário }
    procedure Reparent(const AName, AParent: String);
    procedure Reorder(const AName, AStep: String);
    function AddFields(const AName: String; AItems: TJSONArray): String;
    procedure EditItem(const AName, AProp, AStep: String; AIndex: Integer);
    function TakeWarning: String;
    procedure ShowPage(const AName: String; X, Y: Integer);
    procedure RevealPages(const ANames: String);
    function EventMethods: TJSONArray;
    function LinkEvent(const AName, AProp, AMethod: String): TJSONObject;
    procedure SetProp(const AName, AProp, AValue: String);
    procedure RenameMethods(AList: TJSONArray);
    function ComponentsToJSON: TJSONArray;
    function PropsToJSON(const AName: String): TJSONArray;
    property Form: TPasCraftDesignForm read FForm;
    property FormClass: String read FFormClass;
    property IsModule: Boolean read FModule;
  end;

implementation

{ TPasCraftDesignForm }

procedure TPasCraftDesignForm.EnableDesignMode;
begin
  SetDesigning(True, True);
end;

{ Tudo o que já está no formulário veio de outro: a FCL grava "inherited" e só o que mudou }
procedure TPasCraftDesignForm.MarkInherited;
begin
  SetAncestor(True);
end;

procedure TPasCraftDesignModule.EnableDesignMode;
begin
  SetDesigning(True, True);
end;

var
  // Onde o leitor da FCL procura "DataModule1" em "DataModule1.CDQuery1"
  LinkedModules: TFPList = nil;

function FindLinkedModule(const AName: String): TComponent;
var
  I: Integer;
begin
  if LinkedModules <> nil then
    for I := 0 to LinkedModules.Count - 1 do
    begin
      Result := TComponent(LinkedModules[I]);
      if SameText(Result.Name, AName) then
        Exit;
    end;
  Result := nil;
end;

procedure FreeLinks(ALinks: TFPList);
var
  I: Integer;
begin
  if ALinks = nil then
    Exit;
  if LinkedModules = ALinks then
    LinkedModules := nil;
  for I := 0 to ALinks.Count - 1 do
    TObject(ALinks[I]).Free;
  ALinks.Free;
end;

function AcceptsControls(AControl: TControl): Boolean;
begin
  Result := (AControl is TWinControl) and (csAcceptsControls in AControl.ControlStyle);
end;

const
  // O leitor da FCL trata "OnClick = nil" sozinho, sem avisar. Com um nome, ele avisa
  NoEvent = 'PasCraftNoEvent';

{ "OnClick = nil": o filho desliga um evento do formulário de origem }
function MarkNoEvent(const ALfm: String): String;
var
  Lines: TStringList;
  Name: String;
  I: Integer;
begin
  if Pos(' = nil', ALfm) = 0 then
    Exit(ALfm);
  Lines := TStringList.Create;
  try
    Lines.Text := ALfm;
    for I := 0 to Lines.Count - 1 do
      if Lines[I].EndsWith(' = nil') then
      begin
        Name := Copy(Lines[I], 1, Length(Lines[I]) - Length(' = nil'));
        if Pos('On', Trim(Copy(Name, Name.LastIndexOf('.') + 2, MaxInt))) = 1 then
          Lines[I] := Name + ' = ' + NoEvent;
      end;
    Result := Lines.Text;
  finally
    Lines.Free;
  end;
end;

function NewEvents: TStringList;
begin
  Result := TStringList.Create;
  Result.CaseSensitive := False;
end;

{ TPasCraftFormModel }

constructor TPasCraftFormModel.Create;
begin
  inherited Create;
  FEvents := NewEvents;
  FAncestorEvents := NewEvents;
  FModuleProps := TStringList.Create;
end;

destructor TPasCraftFormModel.Destroy;
begin
  FForm.Free;
  FAncestor.Free;
  FreeLinks(FLinks);
  FModuleProps.Free;
  FEvents.Free;
  FAncestorEvents.Free;
  inherited Destroy;
end;

function TPasCraftFormModel.EventKey(AInstance: TPersistent; const AProp: String): String;
begin
  Result := Format('%p.%s', [Pointer(AInstance), AProp]);
end;

procedure TPasCraftFormModel.ReadMethod(Reader: TReader; Instance: TPersistent;
  PropInfo: PPropInfo; const TheMethodName: string; var Handled: Boolean);
begin
  if TheMethodName = NoEvent then
    FReading.Values[EventKey(Instance, PropInfo^.Name)] := ''
  else
    FReading.Values[EventKey(Instance, PropInfo^.Name)] := TheMethodName;
  Handled := True;
end;

procedure TPasCraftFormModel.WriteMethod(Writer: TWriter; Instance: TPersistent;
  PropInfo: PPropInfo; const MethodValue, DefMethodValue: TMethod; var Handled: Boolean);
var
  Method, Old: String;
begin
  Handled := True;
  Method := FEvents.Values[EventKey(Instance, PropInfo^.Name)];
  Old := '';
  if (Writer.Ancestor <> nil) and (Writer.Ancestor.ClassType = Instance.ClassType) then
    Old := FAncestorEvents.Values[EventKey(Writer.Ancestor, PropInfo^.Name)];
  // Sem método aqui e com um na origem, grava "nil"
  if SameText(Method, Old) then
    Exit;
  Writer.Driver.BeginProperty(Writer.PropertyPath + PropInfo^.Name);
  Writer.Driver.WriteMethodName(Method);
  Writer.Driver.EndProperty;
end;

procedure TPasCraftFormModel.CreateForm;
begin
  FForm := TPasCraftDesignForm.CreateNew(nil);
  FForm.EnableDesignMode;
end;

{ Só depois de pronto: ler o .lfm já encaixado perde a posição e tenta mudar o foco }
procedure TPasCraftFormModel.PlaceForm(AContainer: TWinControl);
var
  Bounds: TRect;
begin
  Bounds := FForm.BoundsRect;
  FForm.Parent := AContainer;
  FForm.BoundsRect := Bounds;
end;

procedure TPasCraftFormModel.NewForm(AContainer: TWinControl);
begin
  FreeAndNil(FForm);
  FreeAndNil(FAncestor);
  FEvents.Clear;
  FAncestorEvents.Clear;
  CreateForm;
  FFormClass := 'TForm1';
  FForm.Name := 'Form1';
  FForm.Caption := 'Form1';
  FForm.SetBounds(300, 200, 480, 320);
  PlaceForm(AContainer);
end;

{ Lê um .lfm por cima do que o formulário já tem. Devolve a classe dele }
function TPasCraftFormModel.ReadLfm(ARoot: TComponent; AEvents: TStringList;
  const ALfm: String): String;
var
  Text: TStringStream;
  Binary: TMemoryStream;
  Reader: TReader;
  DestroyDriver, IsInherited: Boolean;
  RootName: String;
begin
  Text := TStringStream.Create(MarkNoEvent(ALfm));
  Binary := TMemoryStream.Create;
  try
    LRSObjectTextToBinary(Text, Binary);
    Binary.Position := 0;
    Result := GetClassNameFromLRSStream(Binary, IsInherited);
    // "object Nome: TClasse": em modo de design o leitor não aplica o nome
    RootName := Trim(Copy(ALfm, 1, Pos(':', ALfm) - 1));
    ARoot.Name := Trim(Copy(RootName, Pos(' ', RootName) + 1, MaxInt));
    Binary.Position := 0;
    DestroyDriver := False;
    FReading := AEvents;
    Reader := CreateLRSReader(Binary, DestroyDriver);
    try
      Reader.OnSetMethodProperty := @ReadMethod;
      Reader.ReadRootComponent(ARoot);
    finally
      if DestroyDriver then
        Reader.Driver.Free;
      Reader.Free;
    end;
  finally
    Binary.Free;
    Text.Free;
  end;
end;

{ Quantas linhas, a partir da segunda, são propriedades da raiz }
function RootProps(ALines: TStrings): Integer;
begin
  Result := 1;
  while (Result < ALines.Count) and (ALines[Result] <> 'end')
    and (Pos('  object ', ALines[Result]) <> 1) and (Pos('  inherited ', ALines[Result]) <> 1)
    and (Pos('  inline ', ALines[Result]) <> 1) do
    Inc(Result);
  Dec(Result);
end;

{ Tag e os eventos o formulário também tem. O resto fica em AProps, como está no texto }
function TPasCraftFormModel.TakeModuleProps(const ALfm: String; AProps: TStringList): String;
var
  Lines: TStringList;
  Count, I, Old: Integer;
  Name: String;
begin
  Lines := TStringList.Create;
  try
    Lines.Text := ALfm;
    I := 1;
    for Count := 1 to RootProps(Lines) do
    begin
      Name := Trim(Copy(Lines[I], 1, Pos(' = ', Lines[I])));
      if (AnsiIndexText(Name, ['OnCreate', 'OnDestroy', 'Tag']) >= 0) then
      begin
        Inc(I);
        Continue;
      end;
      if Name <> '' then
      begin
        for Old := AProps.Count - 1 downto 0 do
          if Pos('  ' + Name + ' = ', AProps[Old]) = 1 then
            AProps.Delete(Old);
        AProps.Add(Lines[I]);
      end
      else if AProps.Count > 0 then
        // A continuação de um valor com várias linhas
        AProps[AProps.Count - 1] := AProps[AProps.Count - 1] + LineEnding + Lines[I];
      Lines.Delete(I);
    end;
    Result := Lines.Text;
  finally
    Lines.Free;
  end;
end;

function ModuleSize(AProps: TStringList; const AName: String; ADefault: Integer): Integer;
var
  I: Integer;
begin
  Result := ADefault;
  for I := 0 to AProps.Count - 1 do
    if Pos('  ' + AName + ' = ', AProps[I]) = 1 then
      Result := StrToIntDef(Trim(Copy(AProps[I], Pos('=', AProps[I]) + 1, MaxInt)), ADefault);
end;

{ O contrário: tira o que só um formulário tem e devolve o que é do data module }
function TPasCraftFormModel.PutModuleProps(const ALfm: String): String;
var
  Lines, Ignored: TStringList;
  I, Last: Integer;
  Prop: String;
begin
  Ignored := TStringList.Create;
  Lines := TStringList.Create;
  try
    Lines.Text := TakeModuleProps(ALfm, Ignored);
    Last := RootProps(Lines) + 1;
    for I := 0 to FModuleProps.Count - 1 do
    begin
      Prop := FModuleProps[I];
      if Pos('  Height = ', Prop) = 1 then
        Prop := '  Height = ' + IntToStr(FForm.ClientHeight)
      else if Pos('  Width = ', Prop) = 1 then
        Prop := '  Width = ' + IntToStr(FForm.ClientWidth);
      Lines.Insert(Last + I, Prop);
    end;
    Result := Lines.Text;
  finally
    Lines.Free;
    Ignored.Free;
  end;
end;

{ Cada item é a lista dos .lfm de um data module: os de onde ele herda e o dele. Um que não abre
  fica de fora, e quem o usa recebe o aviso }
function TPasCraftFormModel.ReadLinks(AModules: TJSONArray): TFPList;
var
  I, J: Integer;
  Module: TPasCraftDesignModule;
  Events, Ignored: TStringList;
begin
  Result := TFPList.Create;
  LinkedModules := Result;
  if AModules = nil then
    Exit;
  Events := NewEvents;
  Ignored := TStringList.Create;
  try
    for I := 0 to AModules.Count - 1 do
    begin
      Module := TPasCraftDesignModule.CreateNew(nil);
      try
        Module.EnableDesignMode;
        for J := 0 to AModules.Arrays[I].Count - 1 do
          ReadLfm(Module, Events, TakeModuleProps(AModules.Arrays[I].Strings[J], Ignored));
        Result.Add(Module);
      except
        on E: Exception do
        begin
          FWarning := Module.Name + ': ' + E.Message;
          Module.Free;
        end;
      end;
    end;
    // Um pode usar o outro, em qualquer ordem
    GlobalFixupReferences;
    for I := 0 to Result.Count - 1 do
      RemoveFixupReferences(TComponent(Result[I]), '');
  finally
    Ignored.Free;
    Events.Free;
  end;
end;

{ O que o formulário usa de um data module e não foi achado sairia do .lfm sem aviso }
procedure TPasCraftFormModel.WarnLostLinks(const ALfm: String);
var
  Line, Value, Root, Lost: String;
  Module: TComponent;
  P: Integer;
begin
  Lost := '';
  for Line in ALfm.Split([#10]) do
  begin
    P := Pos(' = ', Line);
    if P = 0 then
      Continue;
    Value := Trim(Copy(Line, P + 3, MaxInt));
    P := Pos('.', Value);
    Root := Copy(Value, 1, P - 1);
    // Um texto está entre aspas, e um número não é um nome
    if (P = 0) or not IsValidIdent(Root) or not IsValidIdent(Copy(Value, P + 1, MaxInt))
      or SameText(Root, FForm.Name) or (FForm.FindComponent(Root) <> nil) then
      Continue;
    Module := FindLinkedModule(Root);
    if (Module <> nil) and (Module.FindComponent(Copy(Value, P + 1, MaxInt)) <> nil) then
      Continue;
    if Pos(Value, Lost) = 0 then
      Lost := Lost + IfThen(Lost <> '', ', ') + Value;
  end;
  if Lost <> '' then
    FWarning := Format('Não achei %s, que este formulário usa. Se você mudar algo e salvar, a '
      + 'ligação se perde. Confira se o data module está no projeto e se o nome não mudou.',
      [Lost]);
  RemoveFixupReferences(FForm, '');
end;

{ "CDQuery1", ou "DataModule1.CDQuery1" se está em outro }
function TPasCraftFormModel.PathOf(AComponent: TComponent): String;
begin
  Result := AComponent.Name;
  if (AComponent.Owner <> nil) and (AComponent.Owner <> FForm) and (FLinks <> nil)
    and (FLinks.IndexOf(AComponent.Owner) >= 0) then
    Result := AComponent.Owner.Name + '.' + Result;
end;

{ AAncestors: o .lfm de cada formulário de origem, do primeiro ao pai deste. O filho guarda só
  as diferenças: ele é lido por cima dos outros, e um segundo formulário, só com os de origem,
  fica de lado para a gravação saber o que mudou }
procedure TPasCraftFormModel.SetBase(const AClass: String);
begin
  FBase := nil;
  FModule := SameText(AClass, 'TDataModule');
  if FModule then
    FBase := TDataModule;
  if (AClass = '') or FModule then
    Exit;
  FBase := GetClass(AClass);
  if FBase = nil then
    raise EPasCraftHost.CreateFmt('O designer não tem a classe %s.', [AClass]);
end;

procedure TPasCraftFormModel.Load(AContainer: TWinControl; const ALfm: String;
  AAncestors, AModules: TJSONArray);
var
  I: Integer;
  OldLinks: TFPList;
  LinksText: String;
  Props, OldProps: TStringList;

  function Own(const AText: String; AProps: TStringList): String;
  begin
    Result := AText;
    if FModule then
      Result := TakeModuleProps(AText, AProps);
  end;

var
  OldForm, OldAncestor: TPasCraftDesignForm;
  OldEvents, OldAncestorEvents: TStringList;
  NewClass: String;
begin
  // Se a leitura falhar, o formulário aberto continua como estava
  OldForm := FForm;
  OldEvents := FEvents;
  OldAncestor := FAncestor;
  OldAncestorEvents := FAncestorEvents;
  FAncestor := nil;
  FEvents := NewEvents;
  FAncestorEvents := NewEvents;
  OldProps := FModuleProps;
  FModuleProps := TStringList.Create;
  // Abrir de novo os mesmos data modules poderia ligar para o servidor outra vez
  OldLinks := FLinks;
  LinksText := '';
  if AModules <> nil then
    LinksText := AModules.AsJSON;
  Props := TStringList.Create;
  try
    if (FLinks = nil) or (LinksText <> FLinksText) then
      FLinks := ReadLinks(AModules);
    LinkedModules := FLinks;
    CreateForm;
    if (AAncestors <> nil) and (AAncestors.Count > 0) then
    begin
      FAncestor := TPasCraftDesignForm.CreateNew(nil);
      FAncestor.EnableDesignMode;
      for I := 0 to AAncestors.Count - 1 do
      begin
        ReadLfm(FAncestor, FAncestorEvents, Own(AAncestors.Strings[I], Props));
        ReadLfm(FForm, FEvents, Own(AAncestors.Strings[I], FModuleProps));
      end;
      FForm.MarkInherited;
    end;
    NewClass := ReadLfm(FForm, FEvents, Own(ALfm, FModuleProps));
    WarnLostLinks(ALfm);
    if FModule then
      FForm.Color := clWhite;
    PlaceForm(AContainer);
    if FModule then
    begin
      FForm.ClientWidth := ModuleSize(FModuleProps, 'Width', 150);
      FForm.ClientHeight := ModuleSize(FModuleProps, 'Height', 150);
    end;
  except
    if FForm <> OldForm then
      FForm.Free;
    FForm := OldForm;
    FAncestor.Free;
    FAncestor := OldAncestor;
    FEvents.Free;
    FEvents := OldEvents;
    FAncestorEvents.Free;
    FAncestorEvents := OldAncestorEvents;
    FModuleProps.Free;
    FModuleProps := OldProps;
    if FLinks <> OldLinks then
      FreeLinks(FLinks);
    FLinks := OldLinks;
    LinkedModules := FLinks;
    Props.Free;
    raise;
  end;
  Props.Free;
  OldProps.Free;
  FLinksText := LinksText;
  OldForm.Free;
  if FLinks <> OldLinks then
    FreeLinks(OldLinks);
  OldEvents.Free;
  OldAncestor.Free;
  OldAncestorEvents.Free;
  FFormClass := NewClass;
end;

{ A LCL só grava a versão dentro do Lazarus. Ela é a última propriedade da raiz }
function AddLCLVersion(const ALfm: String): String;
var
  Lines: TStringList;
  I: Integer;
begin
  Lines := TStringList.Create;
  try
    Lines.Text := ALfm;
    I := 1;
    while (I < Lines.Count) and (Lines[I] <> 'end') and (Pos('  object ', Lines[I]) <> 1)
      and (Pos('  inherited ', Lines[I]) <> 1) and (Pos('  inline ', Lines[I]) <> 1) do
      Inc(I);
    Lines.Insert(I, '  LCLVersion = ''' + lcl_version + '''');
    Result := Lines.Text;
  finally
    Lines.Free;
  end;
end;

function TPasCraftFormModel.Save: String;
var
  Text: TStringStream;
  Binary: TMemoryStream;
  Writer: TWriter;
  DestroyDriver: Boolean;
begin
  ArrangeDesigned(FForm, FForm.ClientWidth, FForm.ClientHeight);
  Text := TStringStream.Create('');
  Binary := TMemoryStream.Create;
  try
    DestroyDriver := False;
    Writer := CreateLRSWriter(Binary, DestroyDriver);
    try
      Writer.OnWriteMethodProperty := @WriteMethod;
      Writer.WriteDescendent(FForm, FAncestor);
    finally
      if DestroyDriver then
        Writer.Driver.Free;
      Writer.Free;
    end;
    Binary.Position := 0;
    LRSObjectBinaryToText(Binary, Text);
    // A classe da raiz é a do projeto, não a deste processo
    Result := StringReplace(Text.DataString, ': ' + FForm.ClassName, ': ' + FFormClass, []);
    if FModule then
      Result := PutModuleProps(Result)
    else
      Result := AddLCLVersion(Result);
  finally
    Binary.Free;
    Text.Free;
  end;
end;

function TPasCraftFormModel.Find(const AName: String): TComponent;
begin
  if FForm = nil then
    raise EPasCraftHost.Create('Nenhum formulário aberto.');
  if (AName = '') or SameText(AName, FForm.Name) then
    Exit(FForm);
  Result := FForm.FindComponent(AName);
  if (Result = nil) and (Pos('.', AName) > 0) then
  begin
    Result := FindLinkedModule(Copy(AName, 1, Pos('.', AName) - 1));
    if Result <> nil then
      Result := Result.FindComponent(Copy(AName, Pos('.', AName) + 1, MaxInt));
  end;
  if Result = nil then
    raise EPasCraftHost.CreateFmt('Componente não encontrado: %s', [AName]);
end;

function TPasCraftFormModel.UniqueName(const AClass: String): String;
var
  I: Integer;
begin
  I := 1;
  while FForm.FindComponent(Copy(AClass, 2, MaxInt) + IntToStr(I)) <> nil do
    Inc(I);
  Result := Copy(AClass, 2, MaxInt) + IntToStr(I);
end;

{ O canto do ícone de um componente que não aparece no programa, como a FCL o grava }
procedure PlaceIcon(AComponent: TComponent; ALeft, ATop: Integer);
var
  Info: LongRec;
begin
  Info.Lo := Word(SmallInt(ALeft));
  Info.Hi := Word(SmallInt(ATop));
  AComponent.DesignInfo := LongInt(Info);
end;

{ Põe um item dentro de quem o guarda. Devolve False se não for um par conhecido }
function AddItem(AItem, AParent: TComponent): Boolean;
begin
  Result := True;
  if (AItem is TMenuItem) and (AParent is TMenu) then
    TMenu(AParent).Items.Add(TMenuItem(AItem))
  else if (AItem is TMenuItem) and (AParent is TMenuItem) then
    TMenuItem(AParent).Add(TMenuItem(AItem))
  else if (AItem is TContainedAction) and (AParent is TCustomActionList) then
    TContainedAction(AItem).ActionList := TCustomActionList(AParent)
  else if (AItem is TTabSheet) and (AParent is TPageControl) then
  begin
    TTabSheet(AItem).PageControl := TPageControl(AParent);
    TPageControl(AParent).ActivePage := TTabSheet(AItem);
  end
  else
    Result := False;
end;

function TPasCraftFormModel.Add(const AClass, AParent: String; ALeft, ATop: Integer): String;
var
  ComponentClass: TPersistentClass;
  Component, Parent: TComponent;
  Control: TControl;
  Foreign, ForeignParent: IPasCraftDesigned;
  I, Width, Height: Integer;
begin
  Parent := Find(AParent);
  ComponentClass := GetClass(AClass);
  if (ComponentClass = nil) or not ComponentClass.InheritsFrom(TComponent) then
    raise EPasCraftHost.CreateFmt('Componente não instalado: %s', [AClass]);
  if FModule and ComponentClass.InheritsFrom(TControl) then
    raise EPasCraftHost.CreateFmt('%s aparece na tela, e um data module só guarda os que não '
      + 'aparecem, como os de banco.', [AClass]);
  Component := TComponentClass(ComponentClass).Create(FForm);
  try
    if FModule and Designed(Component, Foreign) then
      raise EPasCraftHost.CreateFmt('%s aparece na tela, e um data module só guarda os que não '
        + 'aparecem, como os de banco.', [AClass]);
    Component.Name := UniqueName(AClass);
    // Os de banco não usam nenhuma das duas bibliotecas de janelas
    if (FBase <> nil) and not FModule and not Designed(Component, Foreign)
      and not (Component is TDataSource)
      and not SameText(Component.UnitName, 'CraftDAC.DB')
      and not SameText(Component.UnitName, 'CraftDAC.MemTable')
      and not SameText(Component.UnitName, 'CraftDAC.Monitor')
      and not SameText(Component.UnitName, 'CraftDAC.Script')
      and not SameText(Component.UnitName, 'CraftDAC.Table') then
      raise EPasCraftHost.CreateFmt('%s é da LCL, e este projeto é só do LMX.', [AClass])
    else if AddItem(Component, Parent) then
      // já está no lugar
    else if Designed(Component, Foreign) then
    begin
      if (Parent <> FForm) and (not Designed(Parent, ForeignParent)
        or not ForeignParent.AddDesignChild(Component)) then
        raise EPasCraftHost.CreateFmt('%s não aceita este componente.', [Parent.Name]);
      Foreign.GetDesignBounds(I, I, Width, Height);
      Foreign.SetDesignBounds(ALeft, ATop, Width, Height);
    end
    else if Component is TControl then
    begin
      if not (Parent is TControl) or not AcceptsControls(TControl(Parent)) then
        raise EPasCraftHost.CreateFmt('%s não aceita outros componentes.', [Parent.Name]);
      Control := TControl(Component);
      Control.SetBounds(ALeft, ATop, Control.Width, Control.Height);
      Control.Parent := TWinControl(Parent);
    end
    else
    begin
      PlaceIcon(Component, ALeft, ATop);
      if (Component is TMainMenu) and (FForm.Menu = nil) and not FModule then
        FForm.Menu := TMainMenu(Component);
    end;
  except
    ForgetEvents(Component);
    Component.Free;
    raise;
  end;
  // As partes que o componente criou, como as metades de um TPairSplitter
  for I := 0 to FForm.ComponentCount - 1 do
    if FForm.Components[I].Name = '' then
      FForm.Components[I].Name := UniqueName(FForm.Components[I].ClassName);
  Result := Component.Name;
end;

{ AName: um ou vários, separados por vírgulas }
{ Uma tabela aberta não deixa mudar os campos. Devolve True se ela estava aberta: depois da
  mudança, OpenTable a abre de novo. No designer, Active pode ser só o que a pessoa pediu }
function CloseTable(ATable: TDataSet): Boolean;
begin
  if (ATable <> nil) and IsPublishedProp(ATable, 'Active') then
  begin
    Result := GetOrdProp(ATable, 'Active') <> 0;
    if Result then
      SetOrdProp(ATable, 'Active', 0);
  end
  else
  begin
    Result := (ATable <> nil) and ATable.Active;
    if Result then
      ATable.Close;
  end;
end;

procedure TPasCraftFormModel.Delete(const AName: String);
var
  Component: TComponent;
  Name, Closed: String;
begin
  Closed := '';
  if Find(AName.Split([','])[0]) = FForm then
    raise EPasCraftHost.Create('O formulário não pode ser apagado.');
  for Name in AName.Split([',']) do
  begin
    Component := FForm.FindComponent(Name);
    if (Component <> nil) and (csAncestor in Component.ComponentState) then
      raise EPasCraftHost.CreateFmt(
        '%s vem do formulário de origem. Apague lá, ou esconda aqui com Visible.', [Name]);
  end;
  for Name in AName.Split([',']) do
  begin
    // Pode ter saído junto com o pai
    Component := FForm.FindComponent(Name);
    if (Component is TField) and CloseTable(TField(Component).DataSet) then
      Closed := Closed + TField(Component).DataSet.Name + ',';
    if Component <> nil then
      DeleteComponent(Component);
  end;
  for Name in Closed.Split([',']) do
    if (Name <> '') and (FForm.FindComponent(Name) is TDataSet) then
      OpenTable(TDataSet(FForm.FindComponent(Name)));
end;

function TPasCraftFormModel.TakeWarning: String;
begin
  Result := FWarning;
  FWarning := '';
end;

{ Muda a ordem entre irmãos: "first", "last", "up" ou "down". Entre controles, o último
  fica na frente }
procedure TPasCraftFormModel.OpenTable(ATable: TDataSet);
begin
  try
    if IsPublishedProp(ATable, 'Active') then
      SetOrdProp(ATable, 'Active', 1)
    else
      ATable.Open;
  except
    // A mudança já foi feita: ela fica, e a tabela fica fechada
    on E: Exception do
      FWarning := E.Message;
  end;
end;

{ Cria campos em uma tabela ou consulta. Todos, ou nenhum }
function TPasCraftFormModel.AddFields(const AName: String; AItems: TJSONArray): String;
var
  Table: TDataSet;
  Added: TFPList;
  Item: TJSONObject;
  Field: TField;
  Kind: Integer;
  FieldName, Name: String;
  I: Integer;
  WasOpen: Boolean;
begin
  if not (Find(AName) is TDataSet) then
    raise EPasCraftHost.CreateFmt('%s não tem campos.', [AName]);
  Table := TDataSet(Find(AName));
  Result := '';
  WasOpen := CloseTable(Table);
  Added := TFPList.Create;
  try
    try
      for I := 0 to AItems.Count - 1 do
      begin
        Item := AItems.Objects[I];
        FieldName := Trim(Item.Get('field', ''));
        Name := Trim(Item.Get('component', ''));
        if FieldName = '' then
          raise EPasCraftHost.Create('Diga o nome do campo.');
        if Table.FindField(FieldName) <> nil then
          raise EPasCraftHost.CreateFmt('%s já tem um campo com o nome %s.', [AName, FieldName]);
        if not IsValidIdent(Name) then
          raise EPasCraftHost.CreateFmt('Nome de componente inválido: %s', [Name]);
        if (FForm.FindComponent(Name) <> nil) or SameText(Name, FForm.Name) then
          raise EPasCraftHost.CreateFmt('Já existe um componente com o nome %s.', [Name]);
        Kind := GetEnumValue(TypeInfo(TFieldType), Item.Get('type', ''));
        if (Kind < 0) or (DefaultFieldClasses[TFieldType(Kind)] = nil) then
          raise EPasCraftHost.CreateFmt('Escolha o tipo do campo %s.', [FieldName]);
        Field := DefaultFieldClasses[TFieldType(Kind)].Create(FForm);
        Added.Add(Field);
        Field.Name := Name;
        Field.FieldName := FieldName;
        if Item.Get('size', 0) > 0 then
          Field.Size := Item.Get('size', 0);
        Kind := GetEnumValue(TypeInfo(TFieldKind), Item.Get('kind', 'fkData'));
        if Kind >= 0 then
          Field.FieldKind := TFieldKind(Kind);
        if Field.FieldKind = fkLookup then
        begin
          if FForm.FindComponent(Item.Get('source', '')) is TDataSet then
            Field.LookupDataSet := TDataSet(FForm.FindComponent(Item.Get('source', '')));
          Field.KeyFields := Item.Get('keys', '');
          Field.LookupKeyFields := Item.Get('sourceKeys', '');
          Field.LookupResultField := Item.Get('result', '');
        end;
        Field.DataSet := Table;
        if Result <> '' then
          Result := Result + ',';
        Result := Result + Name;
      end;
    except
      for I := Added.Count - 1 downto 0 do
        TField(Added[I]).Free;
      raise;
    end;
  finally
    Added.Free;
    if WasOpen then
      OpenTable(Table);
  end;
end;

{ O nome da tabela vem antes do nome de cada campo, e muda junto com o dela }
procedure TPasCraftFormModel.RenameFields(ATable: TDataSet; const AOld: String);
var
  I: Integer;
  Field: TField;
  New: String;
begin
  for I := 0 to ATable.Fields.Count - 1 do
  begin
    Field := ATable.Fields[I];
    if (Field.Owner <> FForm) or (csAncestor in Field.ComponentState)
      or (Length(Field.Name) <= Length(AOld))
      or not SameText(Copy(Field.Name, 1, Length(AOld)), AOld) then
      Continue;
    New := ATable.Name + Copy(Field.Name, Length(AOld) + 1, MaxInt);
    if FForm.FindComponent(New) = nil then
      Field.Name := New;
  end;
end;

{ O lugar, em um espaço deste tamanho, mais perto de onde o controle estava }
function Fit(APlace, ASize, ASpace: Integer): Integer;
begin
  Result := Min(APlace, ASpace - ASize);
  if Result < 0 then
    Result := 0;
end;

{ Muda o pai de um controle. Na tela ele fica onde está, se couber no novo }
procedure TPasCraftFormModel.ReparentControl(AControl, AParent: TComponent);
var
  Control: TControl;
  Parent: TWinControl;
  Foreign, Inside: IPasCraftDesigned;
  Place: TPoint;
  X, Y, L, T, W, H, SpaceW, SpaceH: Integer;
begin
  if Designed(AControl, Foreign) then
  begin
    DesignOrigin(Foreign, X, Y);
    Foreign.GetDesignBounds(L, T, W, H);
    if AParent = FForm then
    begin
      Foreign.LeaveDesignParent;
      SpaceW := FForm.ClientWidth;
      SpaceH := FForm.ClientHeight;
    end
    else
    begin
      if not Designed(AParent, Inside) or not Inside.AddDesignChild(AControl) then
        raise EPasCraftHost.CreateFmt('%s não aceita este componente.', [AParent.Name]);
      Inside.GetDesignBounds(L, T, SpaceW, SpaceH);
      DesignOrigin(Inside, L, T);
      Dec(X, L);
      Dec(Y, T);
    end;
    Foreign.SetDesignBounds(Fit(X, W, SpaceW), Fit(Y, H, SpaceH), W, H);
    Exit;
  end;
  if not (AControl is TControl) or (TControl(AControl).Parent = nil) then
    raise EPasCraftHost.CreateFmt('%s não pode mudar de lugar.', [AControl.Name]);
  if not (AParent is TControl) or not AcceptsControls(TControl(AParent)) then
    raise EPasCraftHost.CreateFmt('%s não aceita outros componentes.', [AParent.Name]);
  Control := TControl(AControl);
  Parent := TWinControl(AParent);
  W := Control.Width;
  H := Control.Height;
  Place := Parent.ScreenToClient(Control.Parent.ClientToScreen(Point(Control.Left, Control.Top)));
  Control.Parent := Parent;
  Control.SetBounds(Fit(Place.X, W, Parent.ClientWidth), Fit(Place.Y, H, Parent.ClientHeight), W, H);
end;

{ AName: um ou vários, separados por vírgulas }
procedure TPasCraftFormModel.Reparent(const AName, AParent: String);
var
  Component, Parent: TComponent;
  Name: String;

  // O pai na árvore da IDE. Um controle solto do LMX não tem nenhum
  function Above(AComponent: TComponent): TComponent;
  var
    Foreign: IPasCraftDesigned;
  begin
    if Designed(AComponent, Foreign) then
      Result := Foreign.DesignParent
    else
      Result := AComponent.GetParentComponent;
  end;

  procedure CheckOutside;
  var
    Outer: TComponent;
  begin
    Outer := Parent;
    while (Outer <> nil) and (Outer <> FForm) do
    begin
      if Outer = Component then
        raise EPasCraftHost.CreateFmt('%s não pode ir para dentro dele mesmo.', [Component.Name]);
      Outer := Above(Outer);
    end;
  end;

begin
  Parent := Find(AParent);
  // Confere tudo antes, para não mudar só metade
  for Name in AName.Split([',']) do
  begin
    Component := Find(Name);
    if (Component = FForm) or (Component.Owner <> FForm) then
      raise EPasCraftHost.CreateFmt('%s não pode mudar de lugar.', [Name]);
    if csAncestor in Component.ComponentState then
      raise EPasCraftHost.CreateFmt('%s vem do formulário de origem. Mude o lugar dele lá.', [Name]);
    CheckOutside;
  end;
  for Name in AName.Split([',']) do
  begin
    Component := Find(Name);
    // Um item de menu precisa antes sair do menu em que está
    if (Component is TMenuItem) and (TMenuItem(Component).Parent <> nil)
      and ((Parent is TMenu) or (Parent is TMenuItem)) then
      TMenuItem(Component).Parent.Remove(TMenuItem(Component));
    if not AddItem(Component, Parent) then
      ReparentControl(Component, Parent);
  end;
  RevealPages(AName);
end;

procedure TPasCraftFormModel.Reorder(const AName, AStep: String);
var
  Component: TComponent;
  Control: TControl;
  Foreign: IPasCraftDesigned;
  Table: TDataSet;
  WasOpen: Boolean;

  function Target(AIndex, ACount: Integer): Integer;
  begin
    case AStep of
      'first': Result := 0;
      'last': Result := ACount - 1;
      'up': Result := AIndex - 1;
    else
      Result := AIndex + 1;
    end;
    if Result < 0 then
      Result := 0;
    if Result >= ACount then
      Result := ACount - 1;
  end;

begin
  Component := Find(AName);
  if Designed(Component, Foreign) then
    Foreign.SetDesignIndex(Target(Foreign.DesignIndex, Foreign.DesignSiblings))
  else if (Component is TField) and (TField(Component).DataSet <> nil) then
  begin
    Table := TField(Component).DataSet;
    WasOpen := CloseTable(Table);
    TField(Component).Index := Target(TField(Component).Index, Table.Fields.Count);
    if WasOpen then
      OpenTable(Table);
  end
  else if (Component is TMenuItem) and (TMenuItem(Component).Parent <> nil) then
    TMenuItem(Component).MenuIndex :=
      Target(TMenuItem(Component).MenuIndex, TMenuItem(Component).Parent.Count)
  else if (Component is TContainedAction) and (TContainedAction(Component).ActionList <> nil) then
    TContainedAction(Component).Index := Target(TContainedAction(Component).Index,
      TContainedAction(Component).ActionList.ActionCount)
  else if (Component is TTabSheet) and (TTabSheet(Component).PageControl <> nil) then
    TTabSheet(Component).PageIndex := Target(TTabSheet(Component).PageIndex,
      TTabSheet(Component).PageControl.PageCount)
  else if (Component is TControl) and (Component <> FForm) then
  begin
    Control := TControl(Component);
    Control.Parent.SetControlIndex(Control,
      Target(Control.Parent.GetControlIndex(Control), Control.Parent.ControlCount));
  end
  else
    raise EPasCraftHost.CreateFmt('%s não tem uma ordem para mudar.', [Component.Name]);
end;

{ Itens de uma coleção, como as colunas de uma lista: "add", "delete", "up" ou "down" }
procedure TPasCraftFormModel.EditItem(const AName, AProp, AStep: String; AIndex: Integer);
var
  Instance: TPersistent;
  Info: PPropInfo;
  Value: TObject;
  Items: TCollection;
begin
  Resolve(AName, AProp, Instance, Info);
  Value := nil;
  if Info^.PropType^.Kind = tkClass then
    Value := GetObjectProp(Instance, Info);
  if not (Value is TCollection) then
    raise EPasCraftHost.CreateFmt('%s não é uma lista de itens.', [AProp]);
  Items := TCollection(Value);
  if AStep = 'add' then
  begin
    Items.Add;
    Exit;
  end;
  if (AIndex < 0) or (AIndex >= Items.Count) then
    raise EPasCraftHost.CreateFmt('%s não tem o item %d.', [AProp, AIndex]);
  case AStep of
    'delete':
      begin
        ForgetEvents(Items.Items[AIndex]);
        Items.Delete(AIndex);
      end;
    'up':
      if AIndex > 0 then
        Items.Items[AIndex].Index := AIndex - 1;
    'down':
      if AIndex < Items.Count - 1 then
        Items.Items[AIndex].Index := AIndex + 1;
  end;
end;

{ A LCL solta os filhos em vez de apagá-los, e eles iriam para o .lfm sem pai }
procedure TPasCraftFormModel.DeleteComponent(AComponent: TComponent);
var
  Family: TFPList;
  I, J: Integer;
begin
  Family := TFPList.Create;
  try
    Family.Add(AComponent);
    I := 0;
    while I < Family.Count do
    begin
      ForgetEvents(TComponent(Family[I]));
      for J := 0 to FForm.ComponentCount - 1 do
        if FForm.Components[J].GetParentComponent = TComponent(Family[I]) then
          Family.Add(FForm.Components[J]);
      Inc(I);
    end;
    // De fora para dentro: há componentes que recriam uma parte que some antes deles.
    // Alguns apagam os próprios filhos, então cada um é procurado antes
    for I := 0 to Family.Count - 1 do
      for J := FForm.ComponentCount - 1 downto 0 do
        if FForm.Components[J] = TComponent(Family[I]) then
        begin
          FForm.Components[J].Free;
          Break;
        end;
  finally
    Family.Free;
  end;
end;

{ O endereço pode ser reaproveitado por outro componente }
procedure TPasCraftFormModel.ForgetEvents(AInstance: TPersistent);
var
  I: Integer;
  Prefix: String;
begin
  Prefix := EventKey(AInstance, '');
  for I := FEvents.Count - 1 downto 0 do
    if Pos(Prefix, FEvents[I]) = 1 then
      FEvents.Delete(I);
end;

{ Tamanho negativo: fica como está }
procedure TPasCraftFormModel.Move(const AName: String; ALeft, ATop, AWidth,
  AHeight: Integer);
var
  Component: TComponent;
  Foreign: IPasCraftDesigned;
  Left, Top, Width, Height: Integer;
begin
  Component := Find(AName);
  if Designed(Component, Foreign) then
  begin
    Foreign.GetDesignBounds(Left, Top, Width, Height);
    if AWidth < 0 then
      AWidth := Width;
    if AHeight < 0 then
      AHeight := Height;
    Foreign.SetDesignBounds(ALeft, ATop, AWidth, AHeight);
    Exit;
  end;
  if not (Component is TControl) then
  begin
    if Component.HasParent then
      raise EPasCraftHost.CreateFmt('%s não tem posição.', [AName]);
    PlaceIcon(Component, ALeft, ATop);
    Exit;
  end;
  if Component = FForm then
  begin
    // A imagem é a área cliente. A posição do formulário na tela não muda aqui
    if AWidth >= 0 then
      FForm.ClientWidth := AWidth;
    if AHeight >= 0 then
      FForm.ClientHeight := AHeight;
    Exit;
  end;
  if AWidth < 0 then
    AWidth := TControl(Component).Width;
  if AHeight < 0 then
    AHeight := TControl(Component).Height;
  TControl(Component).SetBounds(ALeft, ATop, AWidth, AHeight);
end;

{ Clicar em uma aba mostra a página dela. X e Y são da imagem }
procedure TPasCraftFormModel.ShowPage(const AName: String; X, Y: Integer);
var
  Component: TComponent;
  Pages: TPageControl;
  Index: Integer;
begin
  Component := Find(AName);
  if not (Component is TPageControl) then
    Exit;
  Pages := TPageControl(Component);
  Index := Pages.IndexOfPageAt(Pages.ScreenToClient(FForm.ClientToScreen(Point(X, Y))));
  if Index >= 0 then
    Pages.PageIndex := Index;
end;

{ Abre as abas onde está o último dos selecionados: na árvore ele pode estar em uma fechada }
procedure TPasCraftFormModel.RevealPages(const ANames: String);
var
  Component: TComponent;
  Control: TControl;
begin
  Component := FForm.FindComponent(Copy(ANames, ANames.LastIndexOf(',') + 2, MaxInt));
  if not (Component is TControl) then
    Exit;
  Control := TControl(Component);
  while (Control <> nil) and (Control <> FForm) do
  begin
    if (Control is TTabSheet) and (TTabSheet(Control).PageControl <> nil) then
      TTabSheet(Control).PageControl.ActivePage := TTabSheet(Control);
    Control := Control.Parent;
  end;
end;

{ O evento que dois cliques criam, como no Lazarus }
function DefaultEvent(AComponent: TComponent): String;
const
  Names: array[0..3] of String = ('OnClick', 'OnChange', 'OnTimer', 'OnExecute');
var
  I: Integer;
begin
  if AComponent is TCustomForm then
    Exit('OnCreate');
  if (AComponent is TCustomEdit) or (AComponent is TCustomComboBox) then
    Exit('OnChange');
  // Um campo de texto de outra biblioteca, como o do LMX
  if IsPublishedProp(AComponent, 'OnChange') and IsPublishedProp(AComponent, 'Text') then
    Exit('OnChange');
  for I := Low(Names) to High(Names) do
    if IsPublishedProp(AComponent, Names[I]) then
      Exit(Names[I]);
  raise EPasCraftHost.CreateFmt('%s não tem um evento padrão. Escolha um na lista.',
    [AComponent.Name]);
end;

{ Os parâmetros do evento, na forma em que entram no código }
function Signature(AInfo: PPropInfo; out AResult: String): String;
var
  Data: PTypeData;
  P: PByte;
  I: Integer;
  Flags: TParamFlags;
  Part, Name, TypeName: String;

  function NextString: String;
  begin
    Result := PShortString(P)^;
    Inc(P, Length(Result) + 1);
  end;

begin
  Result := '';
  AResult := '';
  Data := GetTypeData(AInfo^.PropType);
  P := @Data^.ParamList[0];
  for I := 1 to Data^.ParamCount do
  begin
    Flags := [];
    System.Move(P^, Flags, SizeOf(Flags));
    Inc(P, SizeOf(Flags));
    Name := NextString;
    TypeName := NextString;
    // Self e o tamanho dos arrays abertos não aparecem no código
    if Flags * [TypInfo.pfHidden, pfHigh, pfSelf, pfVmt, pfResult] <> [] then
      Continue;
    Part := Name + ': ';
    if pfArray in Flags then
      Part := Part + 'array of ';
    Part := Part + TypeName;
    if pfVar in Flags then
      Part := 'var ' + Part
    else if pfOut in Flags then
      Part := 'out ' + Part
    else if pfConstRef in Flags then
      Part := 'constref ' + Part
    else if pfConst in Flags then
      Part := 'const ' + Part;
    if Result <> '' then
      Result := Result + '; ';
    Result := Result + Part;
  end;
  if Data^.MethodKind = mkFunction then
    AResult := NextString;
end;

{ Os métodos que os eventos deste formulário chamam }
function TPasCraftFormModel.EventMethods: TJSONArray;
var
  I: Integer;
  J: Integer;
  Method: String;
  IsHere: Boolean;
begin
  Result := TJSONArray.Create;
  for I := 0 to FEvents.Count - 1 do
  begin
    // Os métodos da origem estão no código dela
    Method := FEvents.ValueFromIndex[I];
    IsHere := True;
    for J := 0 to FAncestorEvents.Count - 1 do
      if SameText(FAncestorEvents.ValueFromIndex[J], Method) then
        IsHere := False;
    if IsHere then
      Result.Add(Method);
  end;
end;

{ Liga um método ao evento. Sem nome, mantém o que já está ligado ou cria o nome usual }
function TPasCraftFormModel.LinkEvent(const AName, AProp, AMethod: String): TJSONObject;
var
  Component: TComponent;
  Info: PPropInfo;
  Prop, Method, Params, ResultType: String;
begin
  // Com vários selecionados, todos chamam o método do primeiro
  Component := Find(AName.Split([','])[0]);
  Prop := AProp;
  if Prop = '' then
    Prop := DefaultEvent(Component);
  Info := GetPropInfo(Component, Prop);
  if (Info = nil) or (Info^.PropType^.Kind <> tkMethod) then
    raise EPasCraftHost.CreateFmt('%s não tem o evento %s.', [Component.Name, Prop]);
  Prop := Info^.Name;
  Method := AMethod;
  if Method = '' then
    Method := FEvents.Values[EventKey(Component, Prop)];
  if Method = '' then
  begin
    if (Component = FForm) and FModule then
      Method := 'DataModule'
    else if Component = FForm then
      Method := 'Form'
    else
      Method := Component.Name;
    if CompareText(Copy(Prop, 1, 2), 'On') = 0 then
      Method := Method + Copy(Prop, 3, MaxInt)
    else
      Method := Method + Prop;
  end;
  SetProp(AName, Prop, Method);
  Params := Signature(Info, ResultType);
  Result := TJSONObject.Create(['name', Method, 'params', Params, 'result', ResultType]);
end;

{ "Font.Color": o objeto Font do componente e a propriedade Color dele.
  "Columns.0.Caption": o primeiro item de uma coleção }
procedure TPasCraftFormModel.Resolve(const AName, AProp: String; out AInstance: TPersistent;
  out AInfo: PPropInfo);
var
  Rest, Part: String;
  Next: TObject;
  P, Index: Integer;
begin
  AInstance := Find(AName);
  Rest := AProp;
  repeat
    P := Pos('.', Rest);
    if P = 0 then
      Part := Rest
    else
      Part := Copy(Rest, 1, P - 1);
    if AInstance is TCollection then
    begin
      Index := StrToIntDef(Part, -1);
      if (P = 0) or (Index < 0) or (Index >= TCollection(AInstance).Count) then
        raise EPasCraftHost.CreateFmt('%s não tem a propriedade %s.', [AName, AProp]);
      AInstance := TCollection(AInstance).Items[Index];
      Rest := Copy(Rest, P + 1, MaxInt);
      Continue;
    end;
    AInfo := GetPropInfo(AInstance, Part);
    if AInfo = nil then
      raise EPasCraftHost.CreateFmt('%s não tem a propriedade %s.', [AName, AProp]);
    if P = 0 then
      Exit;
    Next := nil;
    if AInfo^.PropType^.Kind = tkClass then
      Next := GetObjectProp(AInstance, AInfo);
    if not (Next is TPersistent) then
      raise EPasCraftHost.CreateFmt('%s não tem a propriedade %s.', [AName, AProp]);
    AInstance := TPersistent(Next);
    Rest := Copy(Rest, P + 1, MaxInt);
  until False;
end;

procedure LoadGraphic(AObject: TObject; const AFile: String);
var
  Picture: TPicture;
begin
  if AObject is TPicture then
  begin
    if AFile = '' then
      TPicture(AObject).Clear
    else
      TPicture(AObject).LoadFromFile(AFile);
  end
  else if AFile = '' then
    TGraphic(AObject).Clear
  else if AObject is TCustomIcon then
    TGraphic(AObject).LoadFromFile(AFile)
  else
  begin
    // Um TBitmap só lê .bmp; a TPicture lê os outros formatos e converte
    Picture := TPicture.Create;
    try
      Picture.LoadFromFile(AFile);
      TGraphic(AObject).Assign(Picture.Graphic);
    finally
      Picture.Free;
    end;
  end;
end;

type
  // O que o texto de um nó ou de um item não guarda
  TOldItem = record
    Text: String;
    Image, Selected, State: Integer;
    Expanded, Used: Boolean;
  end;
  TOldItems = array of TOldItem;

{ O item antigo com o mesmo texto. -1: não havia }
function FindOld(var AItems: TOldItems; const AText: String): Integer;
begin
  for Result := 0 to High(AItems) do
    if not AItems[Result].Used and (AItems[Result].Text = AText) then
    begin
      AItems[Result].Used := True;
      Exit;
    end;
  Result := -1;
end;

{ Um nó por linha, com uma tabulação por nível }
function TreeText(ANodes: TTreeNodes): String;
var
  I: Integer;
begin
  Result := '';
  for I := 0 to ANodes.Count - 1 do
    Result := Result + StringOfChar(#9, ANodes[I].Level) + ANodes[I].Text + #10;
end;

procedure SetTreeText(ANodes: TTreeNodes; const AText: String);
var
  Old: TOldItems;
  Lines: TStringList;
  Parents, Opened: TFPList;
  Node: TTreeNode;
  I, Level, Found: Integer;
  Line: String;
begin
  Old := nil;
  SetLength(Old, ANodes.Count);
  for I := 0 to ANodes.Count - 1 do
  begin
    Old[I].Text := ANodes[I].Text;
    Old[I].Image := ANodes[I].ImageIndex;
    Old[I].Selected := ANodes[I].SelectedIndex;
    Old[I].State := ANodes[I].StateIndex;
    Old[I].Expanded := ANodes[I].Expanded;
    Old[I].Used := False;
  end;
  Lines := TStringList.Create;
  Parents := TFPList.Create;
  Opened := TFPList.Create;
  ANodes.BeginUpdate;
  try
    Lines.Text := AText;
    ANodes.Clear;
    for Line in Lines do
    begin
      if Trim(Line) = '' then
        Continue;
      Level := 0;
      while (Level < Length(Line)) and (Line[Level + 1] = #9) do
        Inc(Level);
      I := Level;
      // Um nível só pode começar logo abaixo do anterior
      if Level > Parents.Count then
        Level := Parents.Count;
      Node := nil;
      if Level > 0 then
        Node := TTreeNode(Parents[Level - 1]);
      Node := ANodes.AddChild(Node, Copy(Line, I + 1, MaxInt));
      Parents.Count := Level;
      Parents.Add(Node);
      Found := FindOld(Old, Node.Text);
      if Found >= 0 then
      begin
        Node.ImageIndex := Old[Found].Image;
        Node.SelectedIndex := Old[Found].Selected;
        Node.StateIndex := Old[Found].State;
        if not Old[Found].Expanded then
          Continue;
      end;
      Opened.Add(Node);
    end;
    // Só depois que os filhos existem. Os nós novos aparecem abertos
    for I := 0 to Opened.Count - 1 do
      TTreeNode(Opened[I]).Expanded := TTreeNode(Opened[I]).HasChildren;
  finally
    ANodes.EndUpdate;
    Opened.Free;
    Parents.Free;
    Lines.Free;
  end;
end;

{ Um item por linha, com as outras colunas separadas por tabulações }
function ListText(AItems: TListItems): String;
var
  I, J: Integer;
begin
  Result := '';
  for I := 0 to AItems.Count - 1 do
  begin
    Result := Result + AItems[I].Caption;
    for J := 0 to AItems[I].SubItems.Count - 1 do
      Result := Result + #9 + AItems[I].SubItems[J];
    Result := Result + #10;
  end;
end;

procedure SetListText(AItems: TListItems; const AText: String);
var
  Old: TOldItems;
  Lines: TStringList;
  Item: TListItem;
  Parts: TStringArray;
  I, Found: Integer;
  Line: String;
begin
  Old := nil;
  SetLength(Old, AItems.Count);
  for I := 0 to AItems.Count - 1 do
  begin
    Old[I].Text := AItems[I].Caption;
    Old[I].Image := AItems[I].ImageIndex;
    Old[I].State := AItems[I].StateIndex;
    Old[I].Used := False;
  end;
  Lines := TStringList.Create;
  AItems.BeginUpdate;
  try
    Lines.Text := AText;
    AItems.Clear;
    for Line in Lines do
    begin
      if Trim(Line) = '' then
        Continue;
      Parts := Line.Split([#9]);
      Item := AItems.Add;
      Item.Caption := Parts[0];
      for I := 1 to High(Parts) do
        Item.SubItems.Add(Parts[I]);
      Found := FindOld(Old, Parts[0]);
      if Found >= 0 then
      begin
        Item.ImageIndex := Old[Found].Image;
        Item.StateIndex := Old[Found].State;
      end;
    end;
  finally
    AItems.EndUpdate;
    Lines.Free;
  end;
end;

{ A propriedade de AOwner que aponta para ATarget, ou vazio }
function LinkTo(AOwner, ATarget: TObject): String;
var
  I, Count: Integer;
  List: PPropList;
begin
  Result := '';
  Count := GetPropList(AOwner, List);
  try
    for I := 0 to Count - 1 do
      if (List^[I]^.PropType^.Kind = tkClass) and IsStoredProp(AOwner, List^[I])
        and (GetObjectProp(AOwner, List^[I]) = ATarget) then
        Exit(List^[I]^.Name);
  finally
    if Count > 0 then
      FreeMem(List);
  end;
end;

procedure TPasCraftFormModel.SetObject(AInstance: TPersistent; AInfo: PPropInfo;
  const AValue: String);
var
  Value: TObject;
begin
  if GetTypeData(AInfo^.PropType)^.ClassType.InheritsFrom(TComponent) then
  begin
    if AValue = '' then
      Value := nil
    else
      Value := Find(AValue);
    if (Value <> nil) and
       not Value.InheritsFrom(GetTypeData(AInfo^.PropType)^.ClassType) then
      raise EPasCraftHost.CreateFmt('%s não pode ser usado em %s.', [AValue, AInfo^.Name]);
    try
      SetObjectProp(AInstance, AInfo, Value);
    except
      // Um TDataSource e uma consulta que apontam um para o outro: o erro da FCL não diz onde
      on E: Exception do
      begin
        if (Value = nil) or (Pos('Circular datasource', E.Message) = 0)
          or (LinkTo(Value, AInstance) = '') then
          raise;
        raise EPasCraftHost.CreateFmt('%s já usa %s em %s. Escolha (nenhum) nela primeiro.',
          [AValue, TComponent(AInstance).Name, LinkTo(Value, AInstance)]);
      end;
    end;
    Exit;
  end;
  Value := GetObjectProp(AInstance, AInfo);
  if Value is TStrings then
    TStrings(Value).Text := AValue
  else if Value is TTreeNodes then
    SetTreeText(TTreeNodes(Value), AValue)
  else if Value is TListItems then
    SetListText(TListItems(Value), AValue)
  else if (Value is TPicture) or (Value is TGraphic) then
    LoadGraphic(Value, AValue)
  else
    raise EPasCraftHost.CreateFmt('%s ainda não pode ser editada.', [AInfo^.Name]);
end;

{ AName: um ou vários, separados por vírgulas. Com vários, um que não aceita o valor não
  impede os outros }
procedure TPasCraftFormModel.SetProp(const AName, AProp, AValue: String);
var
  Names: TStringArray;
  Name: String;
  Done: Integer;
begin
  Names := AName.Split([',']);
  if Length(Names) <= 1 then
  begin
    SetOne(AName, AProp, AValue);
    Exit;
  end;
  if SameText(AProp, 'Name') then
    raise EPasCraftHost.Create('Cada componente precisa de um nome diferente.');
  Done := 0;
  for Name in Names do
    try
      SetOne(Name, AProp, AValue);
      Inc(Done);
    except
      on E: Exception do
        FWarning := E.Message;
    end;
  if Done = 0 then
    raise EPasCraftHost.Create(TakeWarning);
end;

{ Os eventos passam a chamar os métodos com o nome novo. A IDE troca o nome deles no código }
procedure TPasCraftFormModel.RenameMethods(AList: TJSONArray);
var
  I, J: Integer;
begin
  if AList = nil then
    Exit;
  for I := 0 to FEvents.Count - 1 do
    for J := 0 to AList.Count - 1 do
      if SameText(FEvents.ValueFromIndex[I], AList.Objects[J].Get('old', '')) then
      begin
        FEvents[I] := FEvents.Names[I] + '=' + AList.Objects[J].Get('new', '');
        Break;
      end;
end;

procedure TPasCraftFormModel.SetOne(const AName, AProp, AValue: String);
const
  // O que não muda a coluna, e uma tabela aberta aceita
  Loose: array of String = ('Name', 'Alignment', 'DisplayLabel', 'DisplayWidth', 'Visible',
    'DisplayFormat', 'EditFormat', 'Tag');
var
  Instance: TPersistent;
  Info: PPropInfo;
  Old: String;
  Table: TDataSet;
  WasOpen: Boolean;
begin
  Resolve(AName, AProp, Instance, Info);
  Table := nil;
  if (Instance is TField) and (Info^.PropType^.Kind <> tkMethod)
    and (IndexText(AProp, Loose) < 0) then
    Table := TField(Instance).DataSet;
  Old := '';
  if Instance is TDataSet then
    Old := TDataSet(Instance).Name;
  WasOpen := CloseTable(Table);
  try
    SetValue(AProp, AValue, Instance, Info);
  finally
    if WasOpen then
      OpenTable(Table);
  end;
  if (Old <> '') and (TDataSet(Instance).Name <> Old) then
    RenameFields(TDataSet(Instance), Old);
end;

{ "0,5" ou "0.5", seja qual for a vírgula do Windows }
function ToFloat(const AText: String): Extended;
var
  Format: TFormatSettings;
begin
  if TryStrToFloat(AText, Result) then
    Exit;
  Format := DefaultFormatSettings;
  if Format.DecimalSeparator = ',' then
    Format.DecimalSeparator := '.'
  else
    Format.DecimalSeparator := ',';
  if not TryStrToFloat(AText, Result, Format) then
    raise EPasCraftHost.CreateFmt('%s não é um número.', [AText]);
end;

const
  // O .lfm guarda o número, e o programa não saberia ler o nome
  ModalNames: array[0..11] of String = ('mrNone', 'mrOK', 'mrCancel', 'mrAbort', 'mrRetry', 'mrIgnore',
    'mrYes', 'mrNo', 'mrAll', 'mrNoToAll', 'mrYesToAll', 'mrClose');

procedure TPasCraftFormModel.SetValue(const AProp, AValue: String; AInstance: TPersistent;
  AInfo: PPropInfo);
var
  Instance: TPersistent;
  Info: PPropInfo;
  Method: String;
  ToInt: TIdentToInt;
  Number: LongInt;
begin
  Instance := AInstance;
  Info := AInfo;
  // A classe no .pas teria que mudar junto
  if (Instance = FForm) and SameText(AProp, 'Name') then
    raise EPasCraftHost.Create('O nome do formulário muda com "Renomear formulário".');
  if (Instance is TComponent) and (csAncestor in TComponent(Instance).ComponentState)
    and SameText(AProp, 'Name') then
    raise EPasCraftHost.CreateFmt('%s vem do formulário de origem: mude o nome lá.',
      [TComponent(Instance).Name]);
  case Info^.PropType^.Kind of
    tkInteger:
      if (Info^.PropType^.Name = 'TModalResult') and (AnsiIndexText(AValue, ModalNames) >= 0) then
        SetOrdProp(Instance, Info, AnsiIndexText(AValue, ModalNames))
      else if Info^.PropType = TypeInfo(TShortCut) then
      begin
        Number := TextToShortCutRaw(AValue);
        if (Number = 0) and (Trim(AValue) <> '') then
          raise EPasCraftHost.CreateFmt('Atalho inválido: %s', [AValue]);
        SetOrdProp(Instance, Info, Number);
      end
      else
      begin
        // clRed, crHandPoint, ANSI_CHARSET...
        ToInt := FindIdentToInt(Info^.PropType);
        if (ToInt = nil) or not ToInt(AValue, Number) then
          Number := LongInt(StrToInt64(AValue));
        SetOrdProp(Instance, Info, Number);
      end;
    tkInt64, tkQWord: SetInt64Prop(Instance, Info, StrToInt64(AValue));
    tkChar, tkWChar, tkUChar:
      if AValue = '' then
        SetOrdProp(Instance, Info, 0)
      else
        SetOrdProp(Instance, Info, Ord(AValue[1]));
    tkEnumeration, tkBool: SetEnumProp(Instance, Info, AValue);
    tkSet: SetSetProp(Instance, Info, AValue);
    tkFloat: SetFloatProp(Instance, Info, ToFloat(AValue));
    tkSString, tkLString, tkAString, tkWString, tkUString:
      SetStrProp(Instance, Info, AValue);
    tkMethod:
      begin
        Method := Trim(AValue);
        if (Method <> '') and not IsValidIdent(Method) then
          raise EPasCraftHost.CreateFmt('Nome de método inválido: %s', [Method]);
        FEvents.Values[EventKey(Instance, Info^.Name)] := Method;
      end;
    tkClass: SetObject(Instance, Info, AValue);
  else
    raise EPasCraftHost.CreateFmt('%s ainda não pode ser editada.', [AProp]);
  end;
end;

{ Falso para o que está em uma aba fechada }
function IsShown(AControl: TControl; AForm: TCustomForm): Boolean;
var
  Sheet: TTabSheet;
begin
  while AControl <> AForm do
  begin
    if AControl is TTabSheet then
    begin
      Sheet := TTabSheet(AControl);
      if (Sheet.PageControl = nil) or (Sheet.PageControl.ActivePage <> Sheet) then
        Exit(False);
    end;
    AControl := AControl.Parent;
    if AControl = nil then
      Exit(False);
  end;
  Result := True;
end;

{ Os campos que são componentes do formulário e, com 'component' vazio, os que só têm a definição }
function TPasCraftFormModel.FieldsToJSON(ATable: TDataSet): TJSONArray;
var
  I: Integer;
  Field: TField;
  Def: TFieldDef;

  procedure AddOne(const AField, AComponent: String; AType: TFieldType; ASize: Integer);
  begin
    Result.Add(TJSONObject.Create(['field', AField, 'component', AComponent,
      'type', GetEnumName(TypeInfo(TFieldType), Ord(AType)), 'size', ASize]));
  end;

begin
  Result := TJSONArray.Create;
  for I := 0 to ATable.Fields.Count - 1 do
  begin
    Field := ATable.Fields[I];
    if Field.Owner = FForm then
      AddOne(Field.FieldName, Field.Name, Field.DataType, Field.Size);
  end;
  for I := 0 to ATable.FieldDefs.Count - 1 do
  begin
    Def := ATable.FieldDefs[I];
    Field := ATable.FindField(Def.Name);
    if (Field = nil) or (Field.Owner <> FForm) then
      AddOne(Def.Name, '', Def.DataType, Def.Size);
  end;
end;

function TPasCraftFormModel.ComponentsToJSON: TJSONArray;
const
  IconSize = 28;
var
  I: Integer;
  Component: TComponent;
  Control: TControl;
  Item: TJSONObject;
  Origin, Client: TPoint;
  Icon: LongRec;
  Foreign: IPasCraftDesigned;
  X, Y, Width, Height: Integer;
begin
  Result := TJSONArray.Create;
  for I := 0 to FForm.ComponentCount - 1 do
  begin
    Component := FForm.Components[I];
    Item := TJSONObject.Create(['name', Component.Name, 'class', Component.ClassName,
      'unit', String(Component.UnitName)]);
    if csAncestor in Component.ComponentState then
      Item.Add('inherited', True);
    Result.Add(Item);
    if Designed(Component, Foreign) then
    begin
      if Foreign.DesignParent = nil then
        Item.Add('parent', FForm.Name)
      else
        Item.Add('parent', Foreign.DesignParent.Name);
      Foreign.GetDesignBounds(X, Y, Width, Height);
      Item.Add('shown', True);
      Item.Add('left', X);
      Item.Add('top', Y);
      DesignOrigin(Foreign, X, Y);
      Item.Add('x', X);
      Item.Add('y', Y);
      Item.Add('width', Width);
      Item.Add('height', Height);
      Item.Add('index', Foreign.DesignIndex);
      Item.Add('container', Foreign.AcceptsDesignChildren);
      Item.Add('clientX', X);
      Item.Add('clientY', Y);
      Continue;
    end;
    if not (Component is TControl) then
    begin
      if Component.GetParentComponent <> nil then
      begin
        Item.Add('parent', Component.GetParentComponent.Name);
        if Component is TMenuItem then
        begin
          Item.Add('caption', TMenuItem(Component).Caption);
          Item.Add('index', TMenuItem(Component).MenuIndex);
          if TMenuItem(Component).ShortCut <> 0 then
            Item.Add('shortcut', ShortCutToText(TMenuItem(Component).ShortCut));
        end
        else if Component is TField then
        begin
          Item.Add('caption', TField(Component).FieldName);
          Item.Add('index', TField(Component).Index);
        end;
      end
      else if not Component.HasParent then
      begin
        // Aparece só no designer, como um ícone
        Icon := LongRec(Component.DesignInfo);
        Item.Add('icon', True);
        Item.Add('shown', True);
        Item.Add('left', SmallInt(Icon.Lo));
        Item.Add('top', SmallInt(Icon.Hi));
        Item.Add('x', SmallInt(Icon.Lo));
        Item.Add('y', SmallInt(Icon.Hi));
        Item.Add('width', IconSize);
        Item.Add('height', IconSize);
        if Component is TDataSet then
          Item.Add('fields', FieldsToJSON(TDataSet(Component)));
      end;
      Continue;
    end;
    Control := TControl(Component);
    if Control.Parent = nil then
      Continue;
    Item.Add('shown', IsShown(Control, FForm));
    // Posição na imagem, que é a área cliente do formulário
    Origin := FForm.ScreenToClient(
      Control.Parent.ClientToScreen(Point(Control.Left, Control.Top)));
    Item.Add('parent', Control.Parent.Name);
    Item.Add('index', Control.Parent.GetControlIndex(Control));
    Item.Add('left', Control.Left);
    Item.Add('top', Control.Top);
    Item.Add('x', Origin.X);
    Item.Add('y', Origin.Y);
    Item.Add('width', Control.Width);
    Item.Add('height', Control.Height);
    Item.Add('container', AcceptsControls(Control));
    if Control is TWinControl then
    begin
      Client := FForm.ScreenToClient(Control.ClientToScreen(Point(0, 0)));
      Item.Add('clientX', Client.X);
      Item.Add('clientY', Client.Y);
    end;
  end;
end;

{ Como a IDE mostra uma propriedade que é um objeto }
function TPasCraftFormModel.ObjectKind(AInstance: TPersistent; AInfo: PPropInfo;
  out AValue: String; out AOptions: TJSONArray): String;
var
  Kind: TClass;
  Value: TObject;
  Graphic: TGraphic;
  Module: TComponent;
  I, J: Integer;
begin
  AOptions := nil;
  AValue := '(' + AInfo^.PropType^.Name + ')';
  Kind := GetTypeData(AInfo^.PropType)^.ClassType;
  Value := GetObjectProp(AInstance, AInfo);
  if Kind.InheritsFrom(TComponent) then
  begin
    if (Value <> nil) and (csSubComponent in TComponent(Value).ComponentStyle) then
      Exit('group');
    if AInfo^.SetProc = nil then
      Exit('readonly');
    AValue := '';
    if Value <> nil then
      AValue := PathOf(TComponent(Value));
    AOptions := TJSONArray.Create(['']);
    for I := 0 to FForm.ComponentCount - 1 do
      if (FForm.Components[I] <> AInstance) and FForm.Components[I].InheritsFrom(Kind) then
        AOptions.Add(FForm.Components[I].Name);
    if FLinks <> nil then
      for J := 0 to FLinks.Count - 1 do
      begin
        Module := TComponent(FLinks[J]);
        for I := 0 to Module.ComponentCount - 1 do
          if Module.Components[I].InheritsFrom(Kind) then
            AOptions.Add(PathOf(Module.Components[I]));
      end;
    Exit('choice');
  end;
  if Value = nil then
    Exit('readonly');
  if Value is TStrings then
  begin
    AValue := TStrings(Value).Text;
    Exit('lines');
  end;
  if Value is TTreeNodes then
  begin
    AValue := TreeText(TTreeNodes(Value));
    Exit('tree');
  end;
  if Value is TListItems then
  begin
    AValue := ListText(TListItems(Value));
    Exit('items');
  end;
  if Value is TCollection then
  begin
    AValue := IntToStr(TCollection(Value).Count);
    Exit('collection');
  end;
  if (Value is TPicture) or (Value is TGraphic) then
  begin
    if Value is TPicture then
      Graphic := TPicture(Value).Graphic
    else
      Graphic := TGraphic(Value);
    AValue := '';
    if (Graphic <> nil) and not Graphic.Empty then
      AValue := Format('%d x %d', [Graphic.Width, Graphic.Height]);
    Exit('picture');
  end;
  if (Value is TPersistent) and
     (GetTypeData(PTypeInfo(Value.ClassInfo))^.PropCount > 0) then
    Exit('group');
  Result := 'readonly';
end;

{ "Columns.0.Width" }
function InCollection(const APath: String): Boolean;
var
  I: Integer;
begin
  for I := 1 to Length(APath) - 1 do
    if (APath[I] = '.') and (APath[I + 1] in ['0'..'9']) then
      Exit(True);
  Result := False;
end;

type
  // GetCursorValues só entrega os nomes a um método
  TNames = class
    List: TJSONArray;
    procedure Add(const AName: String);
  end;

procedure TNames.Add(const AName: String);
begin
  List.Add(AName);
end;

function CursorNames: TJSONArray;
var
  Names: TNames;
begin
  Names := TNames.Create;
  try
    Names.List := TJSONArray.Create;
    GetCursorValues(@Names.Add);
    Result := Names.List;
  finally
    Names.Free;
  end;
end;

function EnumNames(AType: PTypeInfo): TJSONArray;
var
  I: Integer;
begin
  Result := TJSONArray.Create;
  for I := GetTypeData(AType)^.MinValue to GetTypeData(AType)^.MaxValue do
    Result.Add(GetEnumName(AType, I));
end;

function SystemFontSize(AFont: TFont): Integer;
begin
  Result := 0;
  if AFont.PixelsPerInch > 0 then
    Result := Round(Abs(GetFontData(AFont.Reference.Handle).Height) * 72 / AFont.PixelsPerInch);
end;

type
  // GetOwner é protegido
  TOwned = class(TPersistent);

{ Os campos que AInstance pode mostrar, pelo DataSource dela ou, em uma coluna, do dono. nil: a
  tabela está fechada e não diz quais tem }
function FieldNames(AInstance: TPersistent; const AValue: String): TJSONArray;
var
  Source: TObject;
  Table: TDataSet;
  I: Integer;
  Known: Boolean;
begin
  Result := nil;
  while (AInstance <> nil) and not (AInstance is TComponent) do
    AInstance := TOwned(AInstance).GetOwner;
  if (AInstance = nil) or not IsPublishedProp(AInstance, 'DataSource') then
    Exit;
  Source := GetObjectProp(AInstance, 'DataSource');
  if not (Source is TDataSource) or (TDataSource(Source).DataSet = nil) then
    Exit;
  Table := TDataSource(Source).DataSet;
  if (Table.Fields.Count = 0) and (Table.FieldDefs.Count = 0) then
    Exit;
  Result := TJSONArray.Create(['']);
  for I := 0 to Table.Fields.Count - 1 do
    Result.Add(Table.Fields[I].FieldName);
  if Table.Fields.Count = 0 then
    for I := 0 to Table.FieldDefs.Count - 1 do
      Result.Add(Table.FieldDefs[I].Name);
  Known := False;
  for I := 0 to Result.Count - 1 do
    Known := Known or (Result.Strings[I] = AValue);
  if not Known then
    Result.Add(AValue);
end;

function TPasCraftFormModel.PropToJSON(AInstance: TPersistent; AInfo: PPropInfo;
  const APath: String): TJSONObject;
var
  Kind, Value, Color, Name: String;
  Options: TJSONArray;
  ToIdent: TIntToIdent;
  Number: Int64;
  Item: PTypeInfo;
begin
  Options := nil;
  Color := '';
  Kind := 'text';
  case AInfo^.PropType^.Kind of
    tkInteger:
      begin
        Number := GetOrdProp(AInstance, AInfo);
        ToIdent := FindIntToIdent(AInfo^.PropType);
        if AInfo^.PropType = TypeInfo(TShortCut) then
        begin
          Value := '';
          if Number <> 0 then
            Value := ShortCutToTextRaw(TShortCut(Number));
        end
        else if (ToIdent = nil) or not ToIdent(LongInt(Number), Value) then
          Value := IntToStr(Number);
        // Zero é o tamanho do sistema: a pessoa quer saber qual é
        if (Number = 0) and (AInstance is TFont) and SameText(AInfo^.Name, 'Size') then
          Value := IntToStr(SystemFontSize(TFont(AInstance)));
        if AInfo^.PropType^.Name = 'TModalResult' then
        begin
          Kind := 'choice';
          Options := TJSONArray.Create;
          for Name in ModalNames do
            Options.Add(Name);
          if (Number >= 0) and (Number <= High(ModalNames)) then
            Value := ModalNames[Number];
        end;
        // Pelo nome: os do LMX são de outro tipo, com os mesmos valores
        if AInfo^.PropType^.Name = 'TCursor' then
        begin
          Kind := 'choice';
          Options := CursorNames;
        end
        else if (AInfo^.PropType^.Name = 'TColor') or
                (AInfo^.PropType^.Name = 'TGraphicsColor') then
        begin
          Kind := 'color';
          Value := ColorToString(TColor(Number));
          if (TColor(Number) <> clDefault) and (TColor(Number) <> clNone) then
            Color := IntToHex(LongInt(ColorToRGB(TColor(Number))) and $FFFFFF, 6);
        end;
      end;
    tkInt64, tkQWord: Value := IntToStr(GetInt64Prop(AInstance, AInfo));
    tkChar, tkWChar, tkUChar:
      begin
        Number := GetOrdProp(AInstance, AInfo);
        Value := '';
        if (Number >= 32) and (Number < 127) then
          Value := Chr(Number);
      end;
    tkEnumeration, tkBool:
      begin
        Kind := 'choice';
        Value := GetEnumProp(AInstance, AInfo);
        Options := EnumNames(AInfo^.PropType);
      end;
    tkSet:
      begin
        Value := GetSetProp(AInstance, AInfo, True);
        Item := GetTypeData(AInfo^.PropType)^.CompType;
        if (Item <> nil) and (Item^.Kind = tkEnumeration) then
        begin
          Kind := 'set';
          Options := EnumNames(Item);
        end;
      end;
    tkFloat: Value := FloatToStr(GetFloatProp(AInstance, AInfo));
    tkSString, tkLString, tkAString, tkWString, tkUString:
      begin
        Value := GetStrProp(AInstance, AInfo);
        if (AInfo^.Name = 'FieldName') or (AInfo^.Name = 'DataField') then
          Options := FieldNames(AInstance, Value);
        if Options <> nil then
          Kind := 'choice';
      end;
    tkMethod:
      begin
        Kind := 'event';
        Value := FEvents.Values[EventKey(AInstance, AInfo^.Name)];
      end;
    tkClass: Kind := ObjectKind(AInstance, AInfo, Value, Options);
  else
    Kind := 'readonly';
    Value := '(' + AInfo^.PropType^.Name + ')';
  end;
  if (AInfo^.SetProc = nil) and (AInfo^.PropType^.Kind <> tkClass) and (Kind <> 'event') then
    Kind := 'readonly';
  Result := TJSONObject.Create(['name', APath, 'kind', Kind, 'value', Value,
    'color', Color]);
  if Options <> nil then
    Result.Add('options', Options);
end;

{ As propriedades de um objeto e, logo depois de cada grupo, as que estão dentro dele }
procedure TPasCraftFormModel.AddProps(AInstance: TPersistent; const APath: String;
  ADepth: Integer; AList: TJSONArray);
const
  MaxDepth = 3;
var
  List: PPropList;
  Info: PPropInfo;
  I, J, Count: Integer;
  Item: TJSONObject;
  Items: TCollection;
  Path: String;
begin
  Count := GetPropList(AInstance, List);
  if Count = 0 then
    Exit;
  try
    // Em ordem alfabética, como no Lazarus
    for I := 1 to Count - 1 do
    begin
      Info := List^[I];
      J := I - 1;
      while (J >= 0) and (CompareText(List^[J]^.Name, Info^.Name) > 0) do
      begin
        List^[J + 1] := List^[J];
        Dec(J);
      end;
      List^[J + 1] := Info;
    end;
    for I := 0 to Count - 1 do
    begin
      Info := List^[I];
      if (Info^.GetProc = nil) or ((APath <> '') and (Info^.PropType^.Kind = tkMethod)) then
        Continue;
      // No TCDQuery, Connection e MasterSource fazem o papel destas
      if (AInstance is TComponent) and IsPublishedProp(AInstance, 'MasterSource') and
         ((Info^.Name = 'DataSource') or (Info^.Name = 'Database') or (Info^.Name = 'Transaction')) then
        Continue;
      // No TCDMemTable, os índices são criados sozinhos a partir de IndexFieldNames
      if AInstance.ClassNameIs('TCDMemTable') and ((Info^.Name = 'IndexDefs') or (Info^.Name = 'IndexName')
         or (Info^.Name = 'MaxIndexesCount') or (Info^.Name = 'PacketRecords')) then
        Continue;
      // A grade do LMX as mostra em Appearance e em Options
      if ((Info^.Name = 'TitleFont') or (Info^.Name = 'ConfirmDelete'))
        and IsPublishedProp(AInstance, 'Appearance') then
        Continue;
      // O TCDTable escreve o próprio SQL
      if AInstance.ClassNameIs('TCDTable') and (AnsiIndexText(Info^.Name, ['SQL', 'InsertSQL',
         'UpdateSQL', 'DeleteSQL', 'RefreshSQL', 'Params', 'ParamCheck', 'Macros', 'MacroCheck',
         'MacroChar', 'ParseSQL', 'Options', 'IndexDefs', 'IndexName', 'MaxIndexesCount',
         'PacketRecords', 'ServerIndexDefs', 'UsePrimaryKeyAsKey', 'UpdateMode', 'FileName']) >= 0) then
        Continue;
      if (AInstance = FForm) and (FBase <> nil)
        and (GetPropInfo(FBase, Info^.Name) = nil) then
        Continue;
      Path := APath + Info^.Name;
      try
        Item := PropToJSON(AInstance, Info, Path);
      except
        // Um componente com defeito não pode esconder as outras propriedades
        on E: Exception do
          Item := TJSONObject.Create(['name', Path, 'kind', 'readonly', 'value', E.Message]);
      end;
      AList.Add(Item);
      if (Item.Get('kind', '') = 'group') and (ADepth < MaxDepth) then
        AddProps(TPersistent(GetObjectProp(AInstance, Info)), Path + '.', ADepth + 1, AList);
      if Item.Get('kind', '') = 'collection' then
      begin
        Items := TCollection(GetObjectProp(AInstance, Info));
        for J := 0 to Items.Count - 1 do
        begin
          AList.Add(TJSONObject.Create(['name', Path + '.' + IntToStr(J), 'kind', 'item',
            'value', Items.Items[J].DisplayName]));
          AddProps(Items.Items[J], Path + '.' + IntToStr(J) + '.', ADepth, AList);
        end;
      end;
    end;
  finally
    FreeMem(List);
  end;
end;

{ O que todos têm. Um valor que não é o mesmo em todos vem vazio }
function TPasCraftFormModel.CommonProps(const ANames: array of String): TJSONArray;
var
  Others: TJSONArray;
  Item, Other: TJSONObject;
  I, J, K: Integer;
  Kind: String;
begin
  Result := TJSONArray.Create;
  AddProps(Find(ANames[0]), '', 1, Result);
  for K := 1 to High(ANames) do
  begin
    Others := TJSONArray.Create;
    try
      AddProps(Find(ANames[K]), '', 1, Others);
      for I := Result.Count - 1 downto 0 do
      begin
        Item := Result.Objects[I];
        Kind := Item.Get('kind', '');
        Other := nil;
        // Os itens de uma coleção são de cada componente
        if (Item.Get('name', '') <> 'Name') and (Kind <> 'collection') and
           not InCollection(Item.Get('name', '')) then
          for J := 0 to Others.Count - 1 do
            if (Others.Objects[J].Get('name', '') = Item.Get('name', '')) and
               (Others.Objects[J].Get('kind', '') = Kind) then
            begin
              Other := Others.Objects[J];
              Break;
            end;
        if Other = nil then
          Result.Delete(I)
        else if Other.Get('value', '') <> Item.Get('value', '') then
        begin
          Item.Strings['value'] := '';
          Item.Strings['color'] := '';
        end;
      end;
    finally
      Others.Free;
    end;
  end;
end;

{ AName: um ou vários, separados por vírgulas. Vazio: o formulário }
function TPasCraftFormModel.PropsToJSON(const AName: String): TJSONArray;
begin
  if Pos(',', AName) > 0 then
    Exit(CommonProps(AName.Split([','])));
  Result := TJSONArray.Create;
  AddProps(Find(AName), '', 1, Result);
end;

initialization
  RegisterFindGlobalComponentProc(@FindLinkedModule);

end.
