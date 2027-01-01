unit PasCraftHostMain;

{$mode objfpc}{$H+}

{
  Controller: conversa com a IDE.

  Cada linha da entrada é um comando em JSON. Cada resposta é uma linha em JSON seguida
  dos pixels do formulário (BGRA, "imageBytes" bytes). O formulário fica dentro de uma
  janela fora da tela: a IDE mostra a imagem e nunca depende desta janela.
}

interface

procedure StartPasCraftHost;

implementation

uses
  Windows, Classes, SysUtils, Controls, Forms, InterfaceBase, fpjson, jsonparser, PasCraftHostForm,
  PasCraftHostPalette, PasCraftHostCapture, PasCraftHostForeign;

const
  OffScreen = -32000;

type
  TPasCraftHost = class
  private
    FContainer: TForm;
    FModel: TPasCraftFormModel;
    FOutput: THandleStream;
    FLastError: String;
    FPaletteSent: Boolean;
    procedure Place(AItems: TJSONArray);
    function Existing(const ANames: String): String;
    function Execute(ACommand: TJSONObject; AReply: TJSONObject): Boolean;
    procedure Send(AReply: TJSONObject; const AImage: TBytes);
    procedure AppException(Sender: TObject; E: Exception);
  public
    constructor Create;
    destructor Destroy; override;
    procedure Handle(const ALine: String);
  end;

  // Lê a entrada sem parar a janela
  TInputThread = class(TThread)
  private
    FLine: String;
    procedure DoLine;
    procedure DoQuit;
  protected
    procedure Execute; override;
  end;

var
  Host: TPasCraftHost;

{ TPasCraftHost }

constructor TPasCraftHost.Create;
begin
  inherited Create;
  FOutput := THandleStream.Create(GetStdHandle(STD_OUTPUT_HANDLE));
  FModel := TPasCraftFormModel.Create;
  FContainer := TForm.CreateNew(nil);
  FContainer.BorderStyle := bsNone;
  FContainer.ShowInTaskBar := stNever;
  FContainer.SetBounds(OffScreen, OffScreen, 4000, 3000);
  FContainer.Show;
  // Uma caixa de erro fora da tela travaria o processo
  Application.OnException := @AppException;
end;

destructor TPasCraftHost.Destroy;
begin
  FModel.Free;
  FContainer.Free;
  FOutput.Free;
  inherited Destroy;
end;

procedure TPasCraftHost.AppException(Sender: TObject; E: Exception);
begin
  FLastError := E.Message;
end;

{ Vários componentes de uma vez: um passo só de desfazer }
procedure TPasCraftHost.Place(AItems: TJSONArray);
var
  I: Integer;
  Item: TJSONObject;
begin
  for I := 0 to AItems.Count - 1 do
  begin
    Item := AItems.Objects[I];
    FModel.Move(Item.Get('name', ''), Item.Get('left', 0), Item.Get('top', 0),
      Item.Get('width', -1), Item.Get('height', -1));
  end;
end;

{ De uma lista separada por vírgulas, os componentes que ainda existem }
function TPasCraftHost.Existing(const ANames: String): String;
var
  Name: String;
begin
  Result := '';
  for Name in ANames.Split([',']) do
    if (Name <> '') and (FModel.Form.FindComponent(Name) <> nil) then
    begin
      if Result <> '' then
        Result := Result + ',';
      Result := Result + Name;
    end;
end;

{ Destas classes de componentes, as que este processo não tem }
function MissingClasses(ANames: TJSONArray): TJSONArray;
var
  I: Integer;
begin
  Result := TJSONArray.Create;
  for I := 0 to ANames.Count - 1 do
    if GetClass(ANames.Strings[I]) = nil then
      Result.Add(ANames.Strings[I]);
end;

{ Devolve True se o formulário deve ser enviado na resposta }
function TPasCraftHost.Execute(ACommand: TJSONObject; AReply: TJSONObject): Boolean;
var
  Name: String;
begin
  Result := True;
  Name := ACommand.Get('name', '');
  case ACommand.Get('cmd', '') of
    'new': FModel.NewForm(FContainer);
    'load':
    begin
      FModel.SetBase(ACommand.Get('base', ''));
      FModel.Load(FContainer, ACommand.Get('lfm', ''),
        ACommand.Get('ancestors', TJSONArray(nil)), ACommand.Get('modules', TJSONArray(nil)));
    end;
    'add': AReply.Add('added', FModel.Add(ACommand.Get('class', ''), ACommand.Get('parent', ''),
             ACommand.Get('left', 0), ACommand.Get('top', 0)));
    'fields': AReply.Add('added', FModel.AddFields(Name, ACommand.Arrays['items']));
    'delete': FModel.Delete(Name);
    'move': FModel.Move(Name, ACommand.Get('left', 0), ACommand.Get('top', 0),
              ACommand.Get('width', -1), ACommand.Get('height', -1));
    'place': Place(ACommand.Arrays['items']);
    'parent': FModel.Reparent(Name, ACommand.Get('parent', ''));
    'order': FModel.Reorder(Name, ACommand.Get('step', ''));
    'item': FModel.EditItem(Name, ACommand.Get('prop', ''), ACommand.Get('step', ''),
              ACommand.Get('index', 0));
    'page': FModel.ShowPage(Name, ACommand.Get('x', 0), ACommand.Get('y', 0));
    'event': AReply.Add('method', FModel.LinkEvent(Name, ACommand.Get('prop', ''),
               ACommand.Get('value', '')));
    'set':
      begin
        FModel.SetProp(Name, ACommand.Get('prop', ''), ACommand.Get('value', ''));
        FModel.RenameMethods(ACommand.Get('methods', TJSONArray(nil)));
        if SameText(ACommand.Get('prop', ''), 'Name') then
          AReply.Add('added', ACommand.Get('value', '')); // continua selecionado
      end;
    'select': FModel.RevealPages(Name);
    'save': Result := False;
    'classes':
      begin
        AReply.Add('missing', MissingClasses(ACommand.Arrays['names']));
        Exit(False);
      end;
  else
    raise EPasCraftHost.CreateFmt('Comando desconhecido: %s', [ACommand.Get('cmd', '')]);
  end;
  // A IDE guarda sempre a última versão: se este processo cair, nada se perde
  if ACommand.Get('cmd', '') <> 'select' then
  begin
    AReply.Add('lfm', FModel.Save);
    AReply.Add('events', FModel.EventMethods);
  end;
end;

procedure TPasCraftHost.Send(AReply: TJSONObject; const AImage: TBytes);
var
  Line: String;
begin
  AReply.Add('imageBytes', Length(AImage));
  Line := AReply.AsJSON + #10;
  FOutput.WriteBuffer(Line[1], Length(Line));
  if AImage <> nil then
    FOutput.WriteBuffer(AImage[0], Length(AImage));
end;

procedure TPasCraftHost.Handle(const ALine: String);
var
  Data: TJSONData;
  Reply: TJSONObject;
  Image: TBytes;
  Selected: String;
  W, H: Integer;
begin
  Data := nil;
  Image := nil;
  FLastError := '';
  Reply := TJSONObject.Create;
  try
    try
      Data := GetJSON(ALine);
      if not (Data is TJSONObject) then
        raise EPasCraftHost.Create('Comando inválido.');
      Reply.Add('id', TJSONObject(Data).Get('id', 0));
      if Execute(TJSONObject(Data), Reply) then
      begin
        Application.ProcessMessages; // termina de posicionar e desenhar
        Selected := Reply.Get('added', TJSONObject(Data).Get('selected', ''));
        Selected := Existing(Selected);
        Image := CaptureClient(FModel.Form.Handle, W, H);
        if Image <> nil then
          PaintDesigned(FModel.Form, @Image[0], W, H);
        Reply.Add('form', FModel.Form.Name);
        Reply.Add('formClass', FModel.FormClass);
        if FModel.IsModule then
          Reply.Add('caption', FModel.Form.Name)
        else
          Reply.Add('caption', FModel.Form.Caption);
        if FModel.Form.Menu <> nil then
          Reply.Add('menu', FModel.Form.Menu.Name);
        Reply.Add('width', W);
        Reply.Add('height', H);
        Reply.Add('components', FModel.ComponentsToJSON);
        Reply.Add('selected', Selected);
        Reply.Add('props', FModel.PropsToJSON(Selected));
      end;
      if FLastError = '' then
        FLastError := FModel.TakeWarning;
      if FLastError <> '' then
        Reply.Add('warning', FLastError);
    except
      on E: Exception do
      begin
        Image := nil;
        Reply.Clear;
        if Data is TJSONObject then
          Reply.Add('id', TJSONObject(Data).Get('id', 0));
        Reply.Add('error', E.Message);
      end;
    end;
    // Uma vez só, mesmo se o primeiro formulário não abrir
    if not FPaletteSent then
    begin
      Reply.Add('palette', PaletteToJSON);
      Reply.Add('colors', ColorsToJSON);
      Reply.Add('packageErrors', PackageErrorsToJSON);
    end;
    FPaletteSent := True;
    Send(Reply, Image);
  finally
    Reply.Free;
    Data.Free;
  end;
end;

{ TInputThread }

procedure TInputThread.DoLine;
begin
  Host.Handle(FLine);
end;

procedure TInputThread.DoQuit;
begin
  Application.Terminate;
end;

procedure TInputThread.Execute;
var
  Input: THandleStream;
  Buffer: array[0..65535] of Char;
  Pending: String;
  Count, P: Integer;
  Chunk: String;
begin
  Input := THandleStream.Create(GetStdHandle(STD_INPUT_HANDLE));
  try
    Pending := '';
    repeat
      Count := Input.Read(Buffer, SizeOf(Buffer));
      if Count <= 0 then
        Break;
      SetString(Chunk, PChar(@Buffer[0]), Count);
      Pending := Pending + Chunk;
      P := Pos(#10, Pending);
      while P > 0 do
      begin
        FLine := Copy(Pending, 1, P - 1);
        System.Delete(Pending, 1, P);
        if Trim(FLine) <> '' then
          Synchronize(@DoLine);
        P := Pos(#10, Pending);
      end;
    until Terminated;
  finally
    Input.Free;
  end;
  // A IDE fechou: este processo não pode ficar para trás
  Synchronize(@DoQuit);
end;

{ A LCL abre uma janela vazia para representar o programa, e o Windows a põe na barra de
  tarefas. Quem usa a IDE não deve ver este processo. O estilo só vale com a janela escondida. }
procedure LeaveTaskBar;
var
  Window: HWND;
begin
  Window := WidgetSet.AppHandle;
  ShowWindow(Window, SW_HIDE);
  SetWindowLongPtr(Window, GWL_EXSTYLE, (GetWindowLongPtr(Window, GWL_EXSTYLE)
    or WS_EX_TOOLWINDOW) and not WS_EX_APPWINDOW);
end;

procedure StartPasCraftHost;
begin
  LeaveTaskBar;
  RegisterInstalledComponents;
  Host := TPasCraftHost.Create;
  with TInputThread.Create(True) do
  begin
    FreeOnTerminate := True;
    Start;
  end;
end;

finalization
  FreeAndNil(Host);

end.
