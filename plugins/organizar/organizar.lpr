program organizar;

{$mode objfpc}{$H+}

{ Exemplo de plugin do PasCraft. SPDX-License-Identifier: MIT }

uses
  Classes, SysUtils, Math, PasCraftPlugin;

{ Devolve falso e avisa se não há nada selecionado }
function HasSelection(const AContext: TPasCraftContext): Boolean;
begin
  Result := AContext.Selection <> '';
  if not Result then
    ShowStatus('Selecione algumas linhas antes.');
end;

procedure ReplaceLines(const AContext: TPasCraftContext; ALines: TStringList);
var
  NewText: String;
begin
  ALines.TrailingLineBreak := AContext.Selection[Length(AContext.Selection)] = #10;
  NewText := ALines.Text;
  ReplaceSelection(NewText);
end;

{ A ordem do dicionário, também para letras com acento }
function CompareLines(AList: TStringList; A, B: Integer): Integer;
begin
  Result := UnicodeCompareText(UTF8Decode(AList[A]), UTF8Decode(AList[B]));
end;

procedure SortLines(const AContext: TPasCraftContext);
var
  Lines: TStringList;
begin
  if not HasSelection(AContext) then
    Exit;
  Lines := TStringList.Create;
  try
    Lines.Text := AContext.Selection;
    Lines.CustomSort(@CompareLines);
    ReplaceLines(AContext, Lines);
  finally
    Lines.Free;
  end;
end;

{ Largura em caracteres, e não em bytes: o texto é UTF-8 }
function Width(const AText: String): Integer;
begin
  Result := Length(UTF8Decode(AText));
end;

procedure AlignAssignments(const AContext: TPasCraftContext);
var
  Lines: TStringList;
  I, P, Widest: Integer;
  Left: String;
begin
  if not HasSelection(AContext) then
    Exit;
  Lines := TStringList.Create;
  try
    Lines.Text := AContext.Selection;
    Widest := 0;
    for I := 0 to Lines.Count - 1 do
    begin
      P := Pos(':=', Lines[I]);
      if P > 0 then
        Widest := Max(Widest, Width(TrimRight(Copy(Lines[I], 1, P - 1))));
    end;
    for I := 0 to Lines.Count - 1 do
    begin
      P := Pos(':=', Lines[I]);
      if P = 0 then
        Continue;
      Left := TrimRight(Copy(Lines[I], 1, P - 1));
      Lines[I] := Left + StringOfChar(' ', Widest - Width(Left) + 1) + Copy(Lines[I], P, MaxInt);
    end;
    ReplaceLines(AContext, Lines);
  finally
    Lines.Free;
  end;
end;

begin
  AddCommand('Ordenar linhas selecionadas', @SortLines);
  AddCommand('Alinhar atribuições selecionadas', @AlignAssignments);
  RunPlugin;
end.
