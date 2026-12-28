unit PasCraftHostCapture;

{$mode objfpc}{$H+}

{
  View: desenha uma janela fora da tela, com tudo o que há dentro dela, em pixels BGRA.

  O Windows não guarda a imagem de janelas fora da tela, então cada uma é desenhada aqui,
  de trás para a frente, com WM_PRINT. A LCL só pinta o fundo dos controles que usam o
  fundo do pai (painel, grupo) quando o destino é externo: a esses, a mensagem de pintura
  é entregue diretamente.
}

interface

uses
  Windows, SysUtils, Controls, LCLIntf, LMessages;

function CaptureClient(AWindow: HWND; out AWidth, AHeight: Integer): TBytes;

implementation

type
  { Observa se o controle recebeu a pintura }
  TPaintSpy = class
  private
    FOriginal: TWndMethod;
    FPainted: Boolean;
    procedure WndProc(var AMessage: TLMessage);
  end;

procedure TPaintSpy.WndProc(var AMessage: TLMessage);
begin
  if AMessage.Msg = LM_PAINT then
    FPainted := True;
  FOriginal(AMessage);
end;

{ AX, AY: canto da janela no destino. AOriginX, AOriginY: canto da área cliente }
procedure DrawWindow(AWindow: HWND; ADC: HDC; AX, AY, AOriginX, AOriginY: Integer;
  AFlags: LPARAM);
var
  Control: TWinControl;
  Spy: TPaintSpy;
  Paint: TLMPaint;
  PaintStruct: TPaintStruct;
  Inner, Outer: TPoint;
  Saved: Integer;
begin
  Saved := SaveDC(ADC);
  SetViewportOrgEx(ADC, AX, AY, nil);
  Control := FindControl(AWindow);
  if Control = nil then
    SendMessage(AWindow, WM_PRINT, WPARAM(ADC), AFlags)
  else
  begin
    Spy := TPaintSpy.Create;
    try
      Spy.FOriginal := Control.WindowProc;
      Control.WindowProc := @Spy.WndProc;
      try
        SendMessage(AWindow, WM_PRINT, WPARAM(ADC), AFlags);
      finally
        Control.WindowProc := Spy.FOriginal;
      end;
      if not Spy.FPainted then
      begin
        // A área cliente da LCL pode começar depois da do Windows (título do grupo)
        Inner := Default(TPoint);
        Outer := Default(TPoint);
        LCLIntf.ClientToScreen(AWindow, Inner);
        Windows.ClientToScreen(AWindow, Outer);
        SetViewportOrgEx(ADC, AOriginX + Inner.X - Outer.X, AOriginY + Inner.Y - Outer.Y, nil);
        PaintStruct := Default(TPaintStruct);
        PaintStruct.hdc := ADC;
        Windows.GetClientRect(AWindow, PaintStruct.rcPaint);
        Paint := Default(TLMPaint);
        Paint.Msg := LM_PAINT;
        Paint.DC := ADC;
        Paint.PaintStruct := @PaintStruct;
        Control.WindowProc(TLMessage(Paint));
      end;
    finally
      Spy.Free;
    end;
  end;
  RestoreDC(ADC, Saved);
end;

procedure DrawChildren(AWindow: HWND; ADC: HDC; AX, AY: Integer);
var
  Child: HWND;
  Frame, Client: TRect;
  Origin, ParentOrigin: TPoint;
  X, Y, Saved: Integer;
begin
  ParentOrigin := Default(TPoint);
  Windows.ClientToScreen(AWindow, ParentOrigin);
  Child := GetWindow(AWindow, GW_CHILD);
  if Child <> 0 then
    Child := GetWindow(Child, GW_HWNDLAST);
  while Child <> 0 do
  begin
    if GetWindowLong(Child, GWL_STYLE) and WS_VISIBLE <> 0 then
    begin
      Windows.GetWindowRect(Child, Frame);
      X := AX + Frame.Left - ParentOrigin.X;
      Y := AY + Frame.Top - ParentOrigin.Y;
      Origin := Default(TPoint);
      Windows.ClientToScreen(Child, Origin);
      Origin.X := AX + Origin.X - ParentOrigin.X;
      Origin.Y := AY + Origin.Y - ParentOrigin.Y;
      Saved := SaveDC(ADC);
      IntersectClipRect(ADC, X, Y, X + Frame.Right - Frame.Left, Y + Frame.Bottom - Frame.Top);
      DrawWindow(Child, ADC, X, Y, Origin.X, Origin.Y,
        PRF_NONCLIENT or PRF_CLIENT or PRF_ERASEBKGND);
      Windows.GetClientRect(Child, Client);
      IntersectClipRect(ADC, Origin.X, Origin.Y, Origin.X + Client.Right,
        Origin.Y + Client.Bottom);
      DrawChildren(Child, ADC, Origin.X, Origin.Y);
      RestoreDC(ADC, Saved);
    end;
    Child := GetWindow(Child, GW_HWNDPREV);
  end;
end;

function CaptureClient(AWindow: HWND; out AWidth, AHeight: Integer): TBytes;
var
  Info: Windows.TBitmapInfo;
  Client: TRect;
  ScreenDC, DC: HDC;
  Bitmap, Old: HBITMAP;
  Bits: Pointer;
begin
  Result := nil;
  Windows.GetClientRect(AWindow, Client);
  AWidth := Client.Right;
  AHeight := Client.Bottom;
  if (AWidth <= 0) or (AHeight <= 0) then
    Exit;
  FillChar(Info, SizeOf(Info), 0);
  Info.bmiHeader.biSize := SizeOf(Info.bmiHeader);
  Info.bmiHeader.biWidth := AWidth;
  Info.bmiHeader.biHeight := -AHeight; // de cima para baixo
  Info.bmiHeader.biPlanes := 1;
  Info.bmiHeader.biBitCount := 32;
  Bits := nil;
  ScreenDC := GetDC(0);
  DC := CreateCompatibleDC(ScreenDC);
  Bitmap := Windows.CreateDIBSection(DC, Info, DIB_RGB_COLORS, Bits, 0, 0);
  if Bitmap = 0 then
  begin
    DeleteDC(DC);
    ReleaseDC(0, ScreenDC);
    raise Exception.Create('Não foi possível desenhar o formulário.');
  end;
  Old := SelectObject(DC, Bitmap);
  try
    // Sem a moldura: a IDE mostra só a área cliente
    DrawWindow(AWindow, DC, 0, 0, 0, 0, PRF_CLIENT or PRF_ERASEBKGND);
    DrawChildren(AWindow, DC, 0, 0);
    GdiFlush;
    SetLength(Result, AWidth * AHeight * 4);
    Move(Bits^, Result[0], Length(Result));
  finally
    SelectObject(DC, Old);
    DeleteObject(Bitmap);
    DeleteDC(DC);
    ReleaseDC(0, ScreenDC);
  end;
end;

end.
