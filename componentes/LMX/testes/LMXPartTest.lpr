program LMXPartTest;

{$mode objfpc}{$H+}
{$ifdef WINDOWS}{$apptype console}{$endif}

{
  O desenho só do que mudou tem que deixar a imagem igual à do desenho inteiro. Sorteia mouse,
  teclas e o cursor piscando, em várias escalas, em uma janela que só existe na memória: não
  precisa de tela, e serve para todos os sistemas.
}

uses
  Classes, SysUtils, Types, Math, DB, BufDataset, LMX.Graphics, LMX.Controls, LMX.StdCtrls,
  LMX.ExtCtrls, LMX.DBGrids, LMX.Platform, LMX.Keys, LMX.Forms;

type
  { TMemoryWindow }

  TMemoryWindow = class(TLMXWindow)
  public
    Width, Height: Integer;
    Dirty: TRect;
    Shown: Boolean;
    procedure Open(const ATitle: String; ALeft, ATop: Integer; ABehind: PtrUInt); override;
    procedure Close; override;
    procedure SetTitle(const ATitle: String); override;
    procedure SetBehind(ABehind: PtrUInt); override;
    procedure Show; override;
    procedure Hide; override;
    procedure Minimize; override;
    function Visible: Boolean; override;
    function Minimized: Boolean; override;
    function ClientSize: TSize; override;
    procedure Resize(AWidth, AHeight: Integer); override;
    function NeedBits: Boolean; override;
    procedure Redraw(const AArea: TRect); override;
    procedure StartBlink; override;
    procedure Capture(AOn: Boolean); override;
    procedure Tip(const AText: String); override;
    procedure Post(ATask: TLMXTask); override;
    procedure PostClose; override;
    procedure Send(ATask: TLMXTask); override;
    destructor Destroy; override;
  end;

  TMemoryPlatform = class(TLMXPlatform)
  public
    Clipboard: UnicodeString;
    function NewWindow(AOwner: ILMXWindowOwner): TLMXWindow; override;
    function NextEvent: Boolean; override;
    procedure Quit; override;
    function ActiveWindow: PtrUInt; override;
    procedure Activate(AWindow: PtrUInt); override;
    function StopWindows: TObject; override;
    procedure ResumeWindows(AStopped: TObject); override;
    procedure CopyText(AWindow: PtrUInt; const AText: UnicodeString); override;
    function PasteText: UnicodeString; override;
    procedure ShowMessage(const AText: String); override;
    function Confirm(AWindow: PtrUInt; const AText: String): Boolean; override;
    function ProgramFile: String; override;
    function Milliseconds: Double; override;
  end;

var
  Window: TMemoryWindow;
  Zoom: Single = 1;
  Failures: Integer = 0;

procedure TMemoryWindow.Open(const ATitle: String; ALeft, ATop: Integer; ABehind: PtrUInt);
begin
  FHandle := 1;
  FScale := Zoom;
end;

procedure TMemoryWindow.Close;
begin
  if FHandle = 0 then
    Exit;
  FHandle := 0;
  FOwner.WindowGone;
end;

procedure TMemoryWindow.SetTitle(const ATitle: String); begin end;
procedure TMemoryWindow.SetBehind(ABehind: PtrUInt); begin end;
procedure TMemoryWindow.Show; begin Shown := True; end;
procedure TMemoryWindow.Hide; begin Shown := False; end;
procedure TMemoryWindow.Minimize; begin end;
function TMemoryWindow.Visible: Boolean; begin Result := Shown; end;
function TMemoryWindow.Minimized: Boolean; begin Result := False; end;

function TMemoryWindow.ClientSize: TSize;
begin
  Result.cx := Width;
  Result.cy := Height;
end;

procedure TMemoryWindow.Resize(AWidth, AHeight: Integer);
begin
  Width := AWidth;
  Height := AHeight;
end;

function TMemoryWindow.NeedBits: Boolean;
begin
  Result := (FBits = nil) or (FPixelWidth <> Width) or (FPixelHeight <> Height);
  if not Result then
    Exit;
  FPixelWidth := Width;
  FPixelHeight := Height;
  ReAllocMem(FBits, Width * Height * 4);
end;

procedure TMemoryWindow.Redraw(const AArea: TRect);
begin
  if Dirty.Right <= Dirty.Left then
    Dirty := AArea
  else
    Dirty := Rect(Min(Dirty.Left, AArea.Left), Min(Dirty.Top, AArea.Top), Max(Dirty.Right, AArea.Right),
      Max(Dirty.Bottom, AArea.Bottom));
end;

procedure TMemoryWindow.StartBlink; begin end;
procedure TMemoryWindow.Capture(AOn: Boolean); begin end;
procedure TMemoryWindow.Tip(const AText: String); begin end;
procedure TMemoryWindow.Post(ATask: TLMXTask); begin end;
procedure TMemoryWindow.PostClose; begin end;
procedure TMemoryWindow.Send(ATask: TLMXTask); begin end;

destructor TMemoryWindow.Destroy;
begin
  Close;
  FreeMem(FBits);
  inherited Destroy;
end;

function TMemoryPlatform.NewWindow(AOwner: ILMXWindowOwner): TLMXWindow;
begin
  Window := TMemoryWindow.Create(AOwner);
  Result := Window;
end;

function TMemoryPlatform.NextEvent: Boolean; begin Result := False; end;
procedure TMemoryPlatform.Quit; begin end;
function TMemoryPlatform.ActiveWindow: PtrUInt; begin Result := 0; end;
procedure TMemoryPlatform.Activate(AWindow: PtrUInt); begin end;
function TMemoryPlatform.StopWindows: TObject; begin Result := nil; end;
procedure TMemoryPlatform.ResumeWindows(AStopped: TObject); begin end;
procedure TMemoryPlatform.CopyText(AWindow: PtrUInt; const AText: UnicodeString); begin Clipboard := AText; end;
function TMemoryPlatform.PasteText: UnicodeString; begin Result := Clipboard; end;
procedure TMemoryPlatform.ShowMessage(const AText: String); begin end;
function TMemoryPlatform.Confirm(AWindow: PtrUInt; const AText: String): Boolean; begin Result := False; end;
function TMemoryPlatform.ProgramFile: String; begin Result := ParamStr(0); end;
function TMemoryPlatform.Milliseconds: Double; begin Result := GetTickCount64; end;

var
  Form: TLMXForm;
  Sink: ILMXWindowOwner;
  Data: TBufDataset;
  Source: TDataSource;
  Grid: TLMXDBGrid;
  Partial: Integer = 0;
  GridPartial: Integer = 0;

procedure BuildForm;
var
  Panel, Glass: TLMXPanel;
  Edit: TLMXEdit;
  Button: TLMXButton;
  Text: TLMXLabel;
  I: Integer;
begin
  Data := TBufDataset.Create(nil);
  Data.FieldDefs.Add('codigo', ftInteger);
  Data.FieldDefs.Add('nome', ftString, 40);
  Data.FieldDefs.Add('ativo', ftBoolean);
  Data.CreateDataset;
  for I := 1 to 60 do
    Data.AppendRecord([I, 'Cliente número ' + IntToStr(I * 37), Odd(I)]);
  Data.First;
  Source := TDataSource.Create(nil);
  Source.DataSet := Data;
  Form := TLMXForm.Create(nil);
  Form.SetBounds(0, 0, 620, 430);
  Panel := TLMXPanel.Create(Form);
  Panel.Parent := Form;
  Panel.SetBounds(20, 15, 280, 170);
  Panel.ShadowBlur := 18;
  Panel.CornerRadius := 10;
  for I := 0 to 2 do
  begin
    Edit := TLMXEdit.Create(Form);
    Edit.Parent := Panel;
    Edit.SetBounds(13, 11 + I * 41, 171, 29);
    Edit.Text := 'Um texto maior do que o campo ' + IntToStr(I);
    Edit.CornerRadius := I * 6;
    Button := TLMXButton.Create(Form);
    Button.Parent := Panel;
    Button.SetBounds(193, 11 + I * 41, 77, 29);
    Button.Caption := 'Botão ' + IntToStr(I);
    Button.CornerRadius := I * 7;
    Button.Enabled := I < 2;
  end;
  // Um texto que passa do lado, por baixo dos vizinhos
  Text := TLMXLabel.Create(Form);
  Text.Parent := Form;
  Text.AutoSize := False;
  Text.SetBounds(15, 190, 40, 14);
  Text.Caption := 'Este texto passa muito do tamanho do rótulo e fica debaixo de outros';
  Glass := TLMXPanel.Create(Form);
  Glass.Parent := Form;
  Glass.SetBounds(310, 25, 290, 170);
  Glass.Opacity := 0.6;
  Glass.ShadowBlur := 7;
  Edit := TLMXEdit.Create(Form);
  Edit.Parent := Glass;
  Edit.SetBounds(-30, 31, 200, 33);
  Edit.Text := 'fora do painel';
  Button := TLMXButton.Create(Form);
  Button.Parent := Glass;
  Button.SetBounds(50, 90, 111, 35);
  Button.Opacity := 0.5;
  Button.Caption := 'Vidro';
  Grid := TLMXDBGrid.Create(Form);
  Grid.Parent := Form;
  Grid.SetBounds(25, 200, 570, 215);
  Grid.DataSource := Source;
end;

{ Desenha o que foi marcado e compara com o desenho inteiro }
procedure Check(const AWhat: String);
var
  Part: array of LongWord;
  Area: TRect;
  I, Count: Integer;
begin
  Area := Window.Dirty;
  Window.Dirty := Rect(0, 0, 0, 0);
  if Area.Right <= Area.Left then
    Exit;
  Sink.WindowPaint(Area);
  Count := Form.PixelWidth * Form.PixelHeight;
  if Int64(Area.Right - Area.Left) * (Area.Bottom - Area.Top) < Count then
  begin
    Inc(Partial);
    if Area.Top >= Floor(Grid.Top * Zoom) then
      Inc(GridPartial);
  end;
  Part := nil;
  SetLength(Part, Count);
  Move(Form.Bits^, Part[0], Count * 4);
  // Uma área vazia pede o desenho inteiro
  Sink.WindowPaint(Rect(0, 0, 0, 0));
  for I := 0 to Count - 1 do
    if Part[I] <> PLongWord(Form.Bits)[I] then
    begin
      WriteLn('FALHOU ', AWhat, ' na escala ', Zoom: 0: 3, ', em ', I mod Form.PixelWidth, ', ',
        I div Form.PixelWidth, ', com a área ', Area.Left, ', ', Area.Top, ', ', Area.Right, ', ', Area.Bottom);
      Inc(Failures);
      Exit;
    end;
end;

procedure Play;
const
  Keys: array[0..13] of Word = (VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_TAB, VK_NEXT,
    VK_PRIOR, VK_BACK, VK_DELETE, VK_F2, VK_ESCAPE, VK_RETURN);
var
  I, X, Y: Integer;
  Key: Word;
  Shift: TShiftState;
begin
  for I := 1 to 400 do
  begin
    X := Random(Form.PixelWidth);
    Y := Random(Form.PixelHeight);
    Shift := [];
    if Random(4) = 0 then
      Shift := [ssShift];
    case Random(7) of
      0, 1:
      begin
        Sink.WindowMouse(maMove, mbLeft, Shift, False, False, X, Y);
        Check('mover o mouse');
      end;
      2:
      begin
        Sink.WindowMouse(maDown, mbLeft, Shift, Random(5) = 0, True, X, Y);
        Check('apertar');
        Sink.WindowMouse(maMove, mbLeft, Shift, False, True, X + Random(60) - 30, Y + Random(20) - 10);
        Check('arrastar');
        Sink.WindowMouse(maUp, mbLeft, Shift, False, False, X, Y);
        Check('soltar');
      end;
      3, 4:
      begin
        Key := Keys[Random(Length(Keys))];
        Sink.WindowKeyDown(Key, Shift, False, False);
        Check('a tecla ' + IntToStr(Key));
      end;
      5:
      begin
        Sink.WindowText(UnicodeString(Chr(Ord('a') + Random(26))));
        Check('escrever');
      end;
    else
      if Random(2) = 0 then
        Sink.WindowWheel(120 - 240 * Random(2), [], X, Y)
      else
        Sink.WindowBlink;
      Check('a roda ou o cursor');
    end;
  end;
end;

const
  Scales: array[0..6] of Single = (1, 1.25, 1.5, 1.75, 2, 106 / 96, 3);
var
  Old: TLMXPlatform;
  I: Integer;
begin
  DefaultSystemCodePage := CP_UTF8;
  RandSeed := 20270101;
  Old := LMXPlatform;
  LMXPlatform := TMemoryPlatform.Create;
  Old.Free;
  for I := 0 to High(Scales) do
  begin
    Zoom := Scales[I];
    BuildForm;
    Sink := Form;
    Form.Show;
    Check('abrir');
    try
      Play;
    except
      on E: Exception do
      begin
        WriteLn('FALHOU ', E.ClassName, ': ', E.Message);
        Inc(Failures);
      end;
    end;
    Sink := nil;
    Form.Free;
    Source.Free;
    Data.Free;
  end;
  WriteLn(Partial, ' desenhos parciais, ', GridPartial, ' na grade');
  if GridPartial < 50 then
  begin
    WriteLn('FALHOU: a grade quase não teve desenhos parciais');
    Inc(Failures);
  end;
  WriteLn(Failures, ' falha(s)');
  ExitCode := Ord(Failures > 0);
end.
