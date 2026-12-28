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
  Classes, SysUtils, Types, TypInfo, Controls, StdCtrls, Forms, Graphics, LResources, LCLVersion,
  fpjson;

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
    function PropToJSON(AInstance: TPersistent; AInfo: PPropInfo): TJSONObject;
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

function TPasCraftFormModel.Add(const AClass, AParent: String; ALeft, ATop: Integer): String;
var
  ComponentClass: TPersistentClass;
  Component, Parent: TComponent;
begin
  Parent := Find(AParent);
  ComponentClass := GetClass(AClass);
  if (ComponentClass = nil) or not ComponentClass.InheritsFrom(TControl) then
    raise EPasCraftHost.CreateFmt('Componente não instalado: %s', [AClass]);
  if not (Parent is TControl) or not AcceptsControls(TControl(Parent)) then
    raise EPasCraftHost.CreateFmt('%s não aceita outros componentes.', [Parent.Name]);
  Component := TComponentClass(ComponentClass).Create(FForm);
  try
    Component.Name := UniqueName(AClass);
    TControl(Component).SetBounds(ALeft, ATop, TControl(Component).Width,
      TControl(Component).Height);
    TControl(Component).Parent := TWinControl(Parent);
  except
    Component.Free;
    raise;
  end;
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
  I: Integer;
begin
  if AComponent is TWinControl then
    for I := TWinControl(AComponent).ControlCount - 1 downto 0 do
      if TWinControl(AComponent).Controls[I].Owner = FForm then
        DeleteComponent(TWinControl(AComponent).Controls[I]);
  ForgetEvents(AComponent);
  AComponent.Free;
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
    raise EPasCraftHost.CreateFmt('%s não tem posição.', [AName]);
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

procedure TPasCraftFormModel.SetProp(const AName, AProp, AValue: String);
var
  Component: TComponent;
  Info: PPropInfo;
  Method: String;
begin
  Component := Find(AName);
  // A classe no .pas teria que mudar junto
  if (Component = FForm) and SameText(AProp, 'Name') then
    raise EPasCraftHost.Create('O nome do formulário ainda não pode ser mudado.');
  Info := GetPropInfo(Component, AProp);
  if Info = nil then
    raise EPasCraftHost.CreateFmt('%s não tem a propriedade %s.', [AName, AProp]);
  case Info^.PropType^.Kind of
    tkInteger:
      if Info^.PropType^.Name = 'TColor' then
        SetOrdProp(Component, Info, StringToColor(AValue))
      else
        SetOrdProp(Component, Info, StrToInt(AValue));
    tkInt64, tkQWord: SetInt64Prop(Component, Info, StrToInt64(AValue));
    tkEnumeration, tkBool: SetEnumProp(Component, Info, AValue);
    tkSet: SetSetProp(Component, Info, AValue);
    tkFloat: SetFloatProp(Component, Info, StrToFloat(AValue));
    tkSString, tkLString, tkAString, tkWString, tkUString:
      SetStrProp(Component, Info, AValue);
    tkMethod:
      begin
        Method := Trim(AValue);
        if (Method <> '') and not IsValidIdent(Method) then
          raise EPasCraftHost.CreateFmt('Nome de método inválido: %s', [Method]);
        FEvents.Values[EventKey(Component, Info^.Name)] := Method;
      end;
  else
    raise EPasCraftHost.CreateFmt('%s ainda não pode ser editada.', [AProp]);
  end;
end;

function TPasCraftFormModel.ComponentsToJSON: TJSONArray;
var
  I: Integer;
  Component: TComponent;
  Control: TControl;
  Item: TJSONObject;
  Origin, Client: TPoint;
begin
  Result := TJSONArray.Create;
  for I := 0 to FForm.ComponentCount - 1 do
  begin
    Component := FForm.Components[I];
    Item := TJSONObject.Create(['name', Component.Name, 'class', Component.ClassName,
      'unit', String(Component.UnitName)]);
    Result.Add(Item);
    if not (Component is TControl) or (TControl(Component).Parent = nil) then
      Continue;
    Control := TControl(Component);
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

function TPasCraftFormModel.PropToJSON(AInstance: TPersistent;
  AInfo: PPropInfo): TJSONObject;
var
  Kind, Value: String;
  Options: TJSONArray;
  I: Integer;
begin
  Options := nil;
  Kind := 'text';
  case AInfo^.PropType^.Kind of
    tkInteger:
      if AInfo^.PropType^.Name = 'TColor' then
        Value := ColorToString(GetOrdProp(AInstance, AInfo))
      else
      begin
        Kind := 'number';
        Value := IntToStr(GetOrdProp(AInstance, AInfo));
      end;
    tkInt64, tkQWord:
      begin
        Kind := 'number';
        Value := IntToStr(GetInt64Prop(AInstance, AInfo));
      end;
    tkEnumeration, tkBool:
      begin
        Kind := 'choice';
        Value := GetEnumProp(AInstance, AInfo);
        Options := TJSONArray.Create;
        for I := GetTypeData(AInfo^.PropType)^.MinValue to
                 GetTypeData(AInfo^.PropType)^.MaxValue do
          Options.Add(GetEnumName(AInfo^.PropType, I));
      end;
    tkSet: Value := GetSetProp(AInstance, AInfo, True);
    tkFloat: Value := FloatToStr(GetFloatProp(AInstance, AInfo));
    tkSString, tkLString, tkAString, tkWString, tkUString:
      Value := GetStrProp(AInstance, AInfo);
    tkMethod:
      begin
        Kind := 'event';
        Value := FEvents.Values[EventKey(AInstance, AInfo^.Name)];
      end;
  else
    Kind := 'readonly';
    Value := '(' + AInfo^.PropType^.Name + ')';
  end;
  if (Kind <> 'event') and (AInfo^.SetProc = nil) then
    Kind := 'readonly';
  Result := TJSONObject.Create(['name', AInfo^.Name, 'kind', Kind, 'value', Value]);
  if Options <> nil then
    Result.Add('options', Options);
end;

function TPasCraftFormModel.PropsToJSON(const AName: String): TJSONArray;
var
  Component: TComponent;
  List: PPropList;
  I, Count: Integer;
begin
  Component := Find(AName);
  Result := TJSONArray.Create;
  Count := GetPropList(Component, List);
  if Count = 0 then
    Exit;
  try
    for I := 0 to Count - 1 do
      Result.Add(PropToJSON(Component, List^[I]));
  finally
    FreeMem(List);
  end;
end;

end.
