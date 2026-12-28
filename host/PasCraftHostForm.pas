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
  Classes, SysUtils, Types, TypInfo, Controls, StdCtrls, ComCtrls, Menus, ActnList, Forms,
  Graphics, LResources, LCLProc, LCLVersion, fpjson;

type
  EPasCraftHost = class(Exception);

  // Só para poder ligar o modo de design, que é protegido
  TPasCraftDesignForm = class(TForm)
  public
    procedure EnableDesignMode;
  end;

  TPasCraftFormModel = class
  private
    FForm: TPasCraftDesignForm;
    FFormClass: String;
    FEvents: TStringList;
    function EventKey(AInstance: TPersistent; const AProp: String): String;
    procedure ReadMethod(Reader: TReader; Instance: TPersistent; PropInfo: PPropInfo;
      const TheMethodName: string; var Handled: Boolean);
    procedure WriteMethod(Writer: TWriter; Instance: TPersistent; PropInfo: PPropInfo;
      const MethodValue, DefMethodValue: TMethod; var Handled: Boolean);
    procedure CreateForm;
    procedure PlaceForm(AContainer: TWinControl);
    procedure ForgetEvents(AInstance: TPersistent);
    procedure DeleteComponent(AComponent: TComponent);
    function UniqueName(const AClass: String): String;
    procedure Resolve(const AName, AProp: String; out AInstance: TPersistent;
      out AInfo: PPropInfo);
    procedure SetObject(AInstance: TPersistent; AInfo: PPropInfo; const AValue: String);
    function ObjectKind(AInstance: TPersistent; AInfo: PPropInfo; out AValue: String;
      out AOptions: TJSONArray): String;
    function PropToJSON(AInstance: TPersistent; AInfo: PPropInfo;
      const APath: String): TJSONObject;
    procedure AddProps(AInstance: TPersistent; const APath: String; AList: TJSONArray);
  public
    constructor Create;
    destructor Destroy; override;
    procedure NewForm(AContainer: TWinControl);
    procedure Load(AContainer: TWinControl; const ALfm: String);
    function Save: String;
    function Find(const AName: String): TComponent;
    function Add(const AClass, AParent: String; ALeft, ATop: Integer): String;
    procedure Delete(const AName: String);
    procedure Move(const AName: String; ALeft, ATop, AWidth, AHeight: Integer);
    procedure ShowPage(const AName: String; X, Y: Integer);
    function EventMethods: TJSONArray;
    function LinkEvent(const AName, AProp, AMethod: String): TJSONObject;
    procedure SetProp(const AName, AProp, AValue: String);
    function ComponentsToJSON: TJSONArray;
    function PropsToJSON(const AName: String): TJSONArray;
    property Form: TPasCraftDesignForm read FForm;
    property FormClass: String read FFormClass;
  end;

implementation

{ TPasCraftDesignForm }

procedure TPasCraftDesignForm.EnableDesignMode;
begin
  SetDesigning(True, True);
end;

function AcceptsControls(AControl: TControl): Boolean;
begin
  Result := (AControl is TWinControl) and (csAcceptsControls in AControl.ControlStyle);
end;

{ TPasCraftFormModel }

constructor TPasCraftFormModel.Create;
begin
  inherited Create;
  FEvents := TStringList.Create;
  FEvents.CaseSensitive := False;
end;

destructor TPasCraftFormModel.Destroy;
begin
  FForm.Free;
  FEvents.Free;
  inherited Destroy;
end;

function TPasCraftFormModel.EventKey(AInstance: TPersistent; const AProp: String): String;
begin
  Result := Format('%p.%s', [Pointer(AInstance), AProp]);
end;

procedure TPasCraftFormModel.ReadMethod(Reader: TReader; Instance: TPersistent;
  PropInfo: PPropInfo; const TheMethodName: string; var Handled: Boolean);
begin
  FEvents.Values[EventKey(Instance, PropInfo^.Name)] := TheMethodName;
  Handled := True;
end;

procedure TPasCraftFormModel.WriteMethod(Writer: TWriter; Instance: TPersistent;
  PropInfo: PPropInfo; const MethodValue, DefMethodValue: TMethod; var Handled: Boolean);
var
  Method: String;
begin
  Handled := True;
  Method := FEvents.Values[EventKey(Instance, PropInfo^.Name)];
  if Method = '' then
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
  FEvents.Clear;
  CreateForm;
  FFormClass := 'TForm1';
  FForm.Name := 'Form1';
  FForm.Caption := 'Form1';
  FForm.SetBounds(300, 200, 480, 320);
  PlaceForm(AContainer);
end;

procedure TPasCraftFormModel.Load(AContainer: TWinControl; const ALfm: String);
var
  Text: TStringStream;
  Binary: TMemoryStream;
  Reader: TReader;
  DestroyDriver, IsInherited: Boolean;
  OldForm: TPasCraftDesignForm;
  OldEvents: TStringList;
  NewClass, RootName: String;
begin
  Text := TStringStream.Create(ALfm);
  Binary := TMemoryStream.Create;
  try
    LRSObjectTextToBinary(Text, Binary);
    Binary.Position := 0;
    NewClass := GetClassNameFromLRSStream(Binary, IsInherited);
    if IsInherited then
      raise EPasCraftHost.Create('Formulários herdados ainda não são aceitos.');
    // "object Nome: TClasse": em modo de design o leitor não aplica o nome
    RootName := Trim(Copy(ALfm, 1, Pos(':', ALfm) - 1));
    RootName := Trim(Copy(RootName, Pos(' ', RootName) + 1, MaxInt));

    // Se a leitura falhar, o formulário aberto continua como estava
    OldForm := FForm;
    OldEvents := FEvents;
    FEvents := TStringList.Create;
    FEvents.CaseSensitive := False;
    try
      CreateForm;
      FForm.Name := RootName;
      Binary.Position := 0;
      DestroyDriver := False;
      Reader := CreateLRSReader(Binary, DestroyDriver);
      try
        Reader.OnSetMethodProperty := @ReadMethod;
        Reader.ReadRootComponent(FForm);
      finally
        if DestroyDriver then
          Reader.Driver.Free;
        Reader.Free;
      end;
      PlaceForm(AContainer);
    except
      if FForm <> OldForm then
        FForm.Free;
      FForm := OldForm;
      FEvents.Free;
      FEvents := OldEvents;
      raise;
    end;
    OldForm.Free;
    OldEvents.Free;
    FFormClass := NewClass;
  finally
    Binary.Free;
    Text.Free;
  end;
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
    while (I < Lines.Count) and (Lines[I] <> 'end') and (Pos('  object ', Lines[I]) <> 1) do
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
  Text := TStringStream.Create('');
  Binary := TMemoryStream.Create;
  try
    DestroyDriver := False;
    Writer := CreateLRSWriter(Binary, DestroyDriver);
    try
      Writer.OnWriteMethodProperty := @WriteMethod;
      Writer.WriteDescendent(FForm, nil);
    finally
      if DestroyDriver then
        Writer.Driver.Free;
      Writer.Free;
    end;
    Binary.Position := 0;
    LRSObjectBinaryToText(Binary, Text);
    // A classe da raiz é a do projeto, não a deste processo
    Result := StringReplace(Text.DataString, ': ' + FForm.ClassName, ': ' + FFormClass, []);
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
  I: Integer;
begin
  Parent := Find(AParent);
  ComponentClass := GetClass(AClass);
  if (ComponentClass = nil) or not ComponentClass.InheritsFrom(TComponent) then
    raise EPasCraftHost.CreateFmt('Componente não instalado: %s', [AClass]);
  Component := TComponentClass(ComponentClass).Create(FForm);
  try
    Component.Name := UniqueName(AClass);
    if AddItem(Component, Parent) then
      // já está no lugar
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
      if (Component is TMainMenu) and (FForm.Menu = nil) then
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

procedure TPasCraftFormModel.Delete(const AName: String);
var
  Component: TComponent;
begin
  Component := Find(AName);
  if Component = FForm then
    raise EPasCraftHost.Create('O formulário não pode ser apagado.');
  DeleteComponent(Component);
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
begin
  Component := Find(AName);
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
    if Flags * [pfHidden, pfHigh, pfSelf, pfVmt, pfResult] <> [] then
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
begin
  Result := TJSONArray.Create;
  for I := 0 to FEvents.Count - 1 do
    Result.Add(FEvents.ValueFromIndex[I]);
end;

{ Liga um método ao evento. Sem nome, mantém o que já está ligado ou cria o nome usual }
function TPasCraftFormModel.LinkEvent(const AName, AProp, AMethod: String): TJSONObject;
var
  Component: TComponent;
  Info: PPropInfo;
  Prop, Method, Params, ResultType: String;
begin
  Component := Find(AName);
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
    if Component = FForm then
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

{ "Font.Color": o objeto Font do componente e a propriedade Color dele }
procedure TPasCraftFormModel.Resolve(const AName, AProp: String; out AInstance: TPersistent;
  out AInfo: PPropInfo);
var
  Rest, Part: String;
  Next: TObject;
  P: Integer;
begin
  AInstance := Find(AName);
  Rest := AProp;
  repeat
    P := Pos('.', Rest);
    if P = 0 then
      Part := Rest
    else
      Part := Copy(Rest, 1, P - 1);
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
    SetObjectProp(AInstance, AInfo, Value);
    Exit;
  end;
  Value := GetObjectProp(AInstance, AInfo);
  if Value is TStrings then
    TStrings(Value).Text := AValue
  else if (Value is TPicture) or (Value is TGraphic) then
    LoadGraphic(Value, AValue)
  else
    raise EPasCraftHost.CreateFmt('%s ainda não pode ser editada.', [AInfo^.Name]);
end;

procedure TPasCraftFormModel.SetProp(const AName, AProp, AValue: String);
var
  Instance: TPersistent;
  Info: PPropInfo;
  Method: String;
  ToInt: TIdentToInt;
  Number: LongInt;
begin
  Resolve(AName, AProp, Instance, Info);
  // A classe no .pas teria que mudar junto
  if (Instance = FForm) and SameText(AProp, 'Name') then
    raise EPasCraftHost.Create('O nome do formulário ainda não pode ser mudado.');
  case Info^.PropType^.Kind of
    tkInteger:
      if Info^.PropType = TypeInfo(TShortCut) then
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
    tkFloat: SetFloatProp(Instance, Info, StrToFloat(AValue));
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
begin
  Result := TJSONArray.Create;
  for I := 0 to FForm.ComponentCount - 1 do
  begin
    Component := FForm.Components[I];
    Item := TJSONObject.Create(['name', Component.Name, 'class', Component.ClassName,
      'unit', String(Component.UnitName)]);
    Result.Add(Item);
    if not (Component is TControl) then
    begin
      if Component.GetParentComponent <> nil then
        Item.Add('parent', Component.GetParentComponent.Name)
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
  I: Integer;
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
      AValue := TComponent(Value).Name;
    AOptions := TJSONArray.Create(['']);
    for I := 0 to FForm.ComponentCount - 1 do
      if (FForm.Components[I] <> AInstance) and FForm.Components[I].InheritsFrom(Kind) then
        AOptions.Add(FForm.Components[I].Name);
    Exit('choice');
  end;
  if Value = nil then
    Exit('readonly');
  if Value is TStrings then
  begin
    AValue := TStrings(Value).Text;
    Exit('lines');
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
  if (Value is TPersistent) and not (Value is TCollection) and
     (GetTypeData(PTypeInfo(Value.ClassInfo))^.PropCount > 0) then
    Exit('group');
  Result := 'readonly';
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

function TPasCraftFormModel.PropToJSON(AInstance: TPersistent; AInfo: PPropInfo;
  const APath: String): TJSONObject;
var
  Kind, Value, Color: String;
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
          Value := ShortCutToTextRaw(TShortCut(Number))
        else if (ToIdent = nil) or not ToIdent(LongInt(Number), Value) then
          Value := IntToStr(Number);
        if AInfo^.PropType = TypeInfo(TCursor) then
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
      Value := GetStrProp(AInstance, AInfo);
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
  AList: TJSONArray);
const
  MaxDepth = 3;
var
  List: PPropList;
  Info: PPropInfo;
  I, J, Count, Depth: Integer;
  Item: TJSONObject;
  Path: String;
begin
  Count := GetPropList(AInstance, List);
  if Count = 0 then
    Exit;
  Depth := 1;
  for I := 1 to Length(APath) do
    if APath[I] = '.' then
      Inc(Depth);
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
      Path := APath + Info^.Name;
      try
        Item := PropToJSON(AInstance, Info, Path);
      except
        // Um componente com defeito não pode esconder as outras propriedades
        on E: Exception do
          Item := TJSONObject.Create(['name', Path, 'kind', 'readonly', 'value', E.Message]);
      end;
      AList.Add(Item);
      if (Item.Get('kind', '') = 'group') and (Depth < MaxDepth) then
        AddProps(TPersistent(GetObjectProp(AInstance, Info)), Path + '.', AList);
    end;
  finally
    FreeMem(List);
  end;
end;

function TPasCraftFormModel.PropsToJSON(const AName: String): TJSONArray;
begin
  Result := TJSONArray.Create;
  AddProps(Find(AName), '', Result);
end;

end.
