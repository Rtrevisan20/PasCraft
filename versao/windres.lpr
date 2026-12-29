program windres;

{$mode objfpc}{$H+}

{
  O FPC chama o windres, do GNU, para compilar arquivos .rc. O fpcres, que já vem com o FPC,
  também sabe compilá-los, com outros parâmetros: este programa só traduz um no outro.

  O FPC chama assim: windres --include PASTA -O res -D FPC -o SAIDA.res ENTRADA.rc

  O fpcres não lê duas formas antigas, que o windres aceita: as opções de memória do Windows 3,
  sem efeito desde o Windows 95, e textos seguidos sem vírgula. Elas são trocadas antes, em uma
  cópia ao lado do arquivo, porque os caminhos dentro dele partem dali.
}

uses
  Classes, SysUtils;

const
  Ignored: array[0..6] of String =
    ('MOVEABLE', 'FIXED', 'PURE', 'IMPURE', 'PRELOAD', 'LOADONCALL', 'DISCARDABLE');

var
  Arguments: array of String;
  Fixed: String = '';
  I: Integer;

function IsIgnored(const AWord: String): Boolean;
var
  Item: String;
begin
  Result := False;
  for Item in Ignored do
    Result := Result or SameText(Item, AWord);
end;

function Modernize(const AText: String): String;
var
  I, Start: Integer;
  AfterText: Boolean; // o que veio antes, fora espaços e comentários, é um texto
  LineStart: Boolean;
  Part: String;
begin
  Result := '';
  AfterText := False;
  LineStart := True;
  I := 1;
  while I <= Length(AText) do
  begin
    Start := I;
    if AText[I] in [#9, #10, #13, ' '] then
    begin
      if AText[I] = #10 then
        LineStart := True;
      Inc(I);
      Result += AText[Start];
      Continue;
    end;
    if (AText[I] = '#') and LineStart or (Copy(AText, I, 2) = '//') then
    begin
      while (I <= Length(AText)) and (AText[I] <> #10) do
        Inc(I);
      Result += Copy(AText, Start, I - Start);
      Continue;
    end;
    if Copy(AText, I, 2) = '/*' then
    begin
      I := Pos('*/', AText, I + 2);
      if I = 0 then
        I := Length(AText);
      Inc(I, 2);
      Result += Copy(AText, Start, I - Start);
      Continue;
    end;
    LineStart := False;
    if AText[I] = '"' then
    begin
      Inc(I);
      while I <= Length(AText) do
      begin
        if AText[I] = '\' then
          Inc(I)
        else if AText[I] = '"' then
          if Copy(AText, I + 1, 1) = '"' then
            Inc(I)
          else
            Break;
        Inc(I);
      end;
      Inc(I);
      if AfterText then
        Result += ',';
      Result += Copy(AText, Start, I - Start);
      AfterText := True;
      Continue;
    end;
    AfterText := False;
    // Um nome de arquivo sem aspas conta como uma palavra só
    while (I <= Length(AText)) and not (AText[I] in [#9, #10, #13, ' ', '"', ',', '{', '}']) do
      Inc(I);
    if I = Start then
      Inc(I);
    Part := Copy(AText, Start, I - Start);
    // Só entre o tipo do recurso e o conteúdo: no começo da linha seria o nome de um recurso
    if (Trim(Copy(Result, LastDelimiter(#10, Result) + 1, MaxInt)) = '')
      or not IsIgnored(Part) then
      Result += Part;
  end;
end;

procedure Add(const AText: String);
begin
  Insert(AText, Arguments, Length(Arguments));
end;

procedure AddInput(const AFile: String);
var
  Source, Modern: String;
begin
  with TStringStream.Create('') do
  try
    LoadFromFile(AFile);
    Source := DataString;
  finally
    Free;
  end;
  Modern := Modernize(Source);
  if Modern = Source then
  begin
    Add(AFile);
    Exit;
  end;
  Fixed := ChangeFileExt(AFile, '.' + IntToStr(GetProcessID) + '.rc');
  with TStringStream.Create(Modern) do
  try
    SaveToFile(Fixed);
  finally
    Free;
  end;
  Add(Fixed);
end;

begin
  try
    try
      I := 1;
      while I <= ParamCount do
      begin
        case ParamStr(I) of
          '--include': Add('-I');
          '-O': Add('-of');
        else
          if (I = ParamCount) and FileExists(ParamStr(I)) then
            AddInput(ParamStr(I))
          else
            Add(ParamStr(I));
        end;
        Inc(I);
      end;
      ExitCode := ExecuteProcess(ExtractFilePath(ParamStr(0)) + 'fpcres.exe', Arguments);
    finally
      if Fixed <> '' then
        DeleteFile(Fixed);
    end;
  except
    on E: Exception do
    begin
      WriteLn(StdErr, E.Message);
      ExitCode := 1;
    end;
  end;
end.
