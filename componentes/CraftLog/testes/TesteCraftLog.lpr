program TesteCraftLog;

{$mode objfpc}{$H+}

{ Testes do CraftLog. Tudo fica em uma pasta "log-teste" ao lado do programa, apagada no começo. }

uses
  {$IFDEF UNIX}cthreads,{$ENDIF}
  Classes, SysUtils, CraftLog;

type
  TWriter = class(TThread)
  protected
    procedure Execute; override;
  end;

  // Escreve no próprio log a cada registro
  TLoop = class(TLogTarget)
    Count: Integer;
    procedure Write(const aEntry: TLogEntry); override;
  end;

  TBroken = class(TLogTarget)
    procedure Write(const aEntry: TLogEntry); override;
  end;

var
  Folder: string;
  L: TCraftLog;
  Failures: Integer = 0;

procedure Check(const aName: string; aOk: Boolean);
begin
  if aOk then
    WriteLn('ok     ', aName)
  else
  begin
    WriteLn('FALHOU ', aName);
    Inc(Failures);
  end;
end;

// Lê com o log ainda aberto
function Lines(const aFile: string): TStringList;
var
  F: TFileStream;
begin
  Result := TStringList.Create;
  if not FileExists(aFile) then
    Exit;
  F := TFileStream.Create(aFile, fmOpenRead or fmShareDenyNone);
  try
    Result.LoadFromStream(F);
  finally
    F.Free;
  end;
end;

function Content(const aFile: string): string;
begin
  with Lines(aFile) do
  try
    Result := Text;
  finally
    Free;
  end;
end;

procedure TWriter.Execute;
var
  i: Integer;
begin
  for i := 1 to 500 do
    L.Info('thread linha %d fim', [i]);
end;

procedure TLoop.Write(const aEntry: TLogEntry);
begin
  Inc(Count);
  L.Info('de dentro');
end;

procedure TBroken.Write(const aEntry: TLogEntry);
begin
  raise Exception.Create('destino quebrado');
end;

procedure TestLevels;
begin
  L := TCraftLog.Create(Folder + 'sub/niveis.log');
  Check('não cria o arquivo antes da hora', not FileExists(Folder + 'sub/niveis.log'));
  L.Level := llInfo;
  L.Debug('escondido');
  L.Info('visível %d', [7]);
  L.Warning('aviso');
  L.Enabled := False;
  L.Fatal('desligado');
  L.Enabled := True;
  L.Info('número %d', ['texto']);
  L.Info('100% pronto');
  with Lines(Folder + 'sub/niveis.log') do
  try
    Check('quatro registros', Count = 4);
    Check('linha com data, nível e texto', (Count > 0) and (Length(Strings[0]) > 30)
      and (Copy(Strings[0], 5, 1) = '-') and (Copy(Strings[0], 25, 6) = 'INFO  ')
      and (Pos('] visível 7', Strings[0]) > 0));
    Check('formato errado não perde o registro', Pos('número %d (', Text) > 0);
    Check('% sem valores', Pos('100% pronto', Text) > 0);
  finally
    Free;
  end;
  L.FileLog.Clear;
  L.Info('depois');
  Check('limpa', Pos('visível', Content(Folder + 'sub/niveis.log')) = 0);
  L.Free;
end;

procedure TestText;
var
  Ansi: RawByteString;
begin
  L := TCraftLog.Create(Folder + 'texto.log');
  L.Info('ação');
  Ansi := 'a' + #$E7 + #$E3 + 'o';
  SetCodePage(Ansi, 1252, False);
  L.Info(Ansi);
  L.Info('');
  L.Info('um'#13#10'2027-01-01 00:00:00.000 ERROR falso'#10'tres');
  with Lines(Folder + 'texto.log') do
  try
    Check('texto em UTF-8', Pos('a' + #$C3#$A7#$C3#$A3 + 'o', Strings[0]) > 0);
    Check('converte o que é do Windows', Pos('a' + #$C3#$A7#$C3#$A3 + 'o', Strings[1]) > 0);
    Check('linhas a mais ficam recuadas', (Count = 6) and (Copy(Strings[4], 1, 8) = '    2027'));
  finally
    Free;
  end;
  L.Free;
end;

procedure TestSize;
var
  i: Integer;
begin
  L := TCraftLog.Create(Folder + 'tamanho.log');
  L.FileLog.MaxSize := 1000;
  L.FileLog.MaxFiles := 3;
  for i := 1 to 200 do
    L.Info('linha %d.', [i]);
  Check('guarda três arquivos', FileExists(Folder + 'tamanho.log')
    and FileExists(Folder + 'tamanho.1.log') and FileExists(Folder + 'tamanho.2.log')
    and not FileExists(Folder + 'tamanho.3.log'));
  Check('o atual tem o último', Pos('linha 200.', Content(Folder + 'tamanho.log')) > 0);
  Check('respeita o tamanho', Length(Content(Folder + 'tamanho.1.log')) <= 1000);
  Check('sem erros', L.LastError = '');
  L.Free;
end;

procedure TestHeld;
var
  Held: TFileStream;
  i: Integer;
begin
  L := TCraftLog.Create(Folder + 'preso.log');
  L.FileLog.MaxSize := 500;
  L.Info('primeira');
  // Quem lê sem deixar renomear
  Held := TFileStream.Create(Folder + 'preso.log', fmOpenRead or fmShareDenyNone);
  for i := 1 to 30 do
    L.Info('linha %d.', [i]);
  Check('preso por outro programa, continua gravando',
    Pos('linha 30.', Content(Folder + 'preso.log')) > 0);
  Held.Free;
  L.Free;
end;

procedure Touch(const aName: string);
begin
  TFileStream.Create(Folder + aName, fmCreate).Free;
end;

procedure TestDaily;
var
  Today: string;
begin
  Touch('dia-2001-01-01.log');
  Touch('dia-2001-01-02.log');
  Touch('dia-2001-01-03.log');
  Touch('dia-importante.log');
  Touch('dia-2001-99-99.log');
  L := TCraftLog.Create(Folder + 'dia.log');
  L.FileLog.Rotation := lrDaily;
  L.FileLog.MaxFiles := 2;
  L.Info('hoje');
  Today := Folder + 'dia-' + FormatDateTime('yyyy"-"mm"-"dd', Date) + '.log';
  Check('arquivo do dia', Pos('hoje', Content(Today)) > 0);
  Check('informa o arquivo em uso', SameFileName(L.FileLog.CurrentFile, ExpandFileName(Today)));
  Check('apaga os dias antigos', not FileExists(Folder + 'dia-2001-01-02.log')
    and FileExists(Folder + 'dia-2001-01-03.log'));
  Check('não apaga o que não é do log', FileExists(Folder + 'dia-importante.log')
    and FileExists(Folder + 'dia-2001-99-99.log'));
  L.Free;
end;

procedure TestCopies;
var
  Other: TCraftLog;
begin
  L := TCraftLog.Create(Folder + 'dois.log');
  Other := TCraftLog.Create(Folder + 'dois.log');
  L.Info('primeiro');
  Other.Info('segundo');
  Check('dois programas, dois arquivos', (Pos('primeiro', Content(Folder + 'dois.log')) > 0)
    and (Pos('segundo', Content(Folder + 'dois-2.log')) > 0));
  Other.Free;
  L.Free;
end;

procedure TestThreads;
var
  Writers: array[1..8] of TWriter;
  i, Good: Integer;
begin
  L := TCraftLog.Create(Folder + 'threads.log');
  for i := 1 to 8 do
    Writers[i] := TWriter.Create(False);
  for i := 1 to 8 do
  begin
    Writers[i].WaitFor;
    Writers[i].Free;
  end;
  Good := 0;
  with Lines(Folder + 'threads.log') do
  try
    for i := 0 to Count - 1 do
      if (Pos('] thread linha ', Strings[i]) > 0) and (Copy(Strings[i], Length(Strings[i]) - 3, 4) = ' fim') then
        Inc(Good);
    Check('8 threads, 4000 linhas inteiras', (Count = 4000) and (Good = 4000));
  finally
    Free;
  end;
  L.Free;
end;

procedure Fail;
begin
  raise EArgumentException.Create('valor inválido');
end;

procedure TestException;
var
  Text: string;
  Kept: Exception;
begin
  L := TCraftLog.Create(Folder + 'excecao.log');
  try
    Fail;
  except
    on E: Exception do
      L.Error(E, 'Ao gravar');
  end;
  Text := Content(Folder + 'excecao.log');
  Check('exceção com classe e mensagem',
    Pos('Ao gravar: EArgumentException: valor inválido', Text) > 0);
  Check('pilha com a linha', (Pos('line', Text) > 0) and (Pos('TesteCraftLog.lpr', Text) > 0));
  Kept := Exception.Create('solta');
  L.Fatal(Kept);
  Kept.Free;
  Check('exceção fora do except', Pos('Exception: solta', Content(Folder + 'excecao.log')) > 0);
  L.Free;
end;

procedure TestTargets;
var
  Loop: TLoop;
begin
  L := TCraftLog.Create(Folder + 'destinos.log');
  L.AddTarget(TBroken.Create);
  Loop := TLoop.Create;
  L.AddTarget(Loop);
  L.Info('um');
  Check('um destino que usa o log não entra em laço', Loop.Count = 1);
  Check('um destino quebrado não derruba', L.LastError = 'destino quebrado');
  Loop.Level := llError;
  L.Info('dois');
  Check('nível de cada destino', Loop.Count = 1);
  L.AddTarget(TLogConsole.Create);
  L.AddTarget(TLogDebugger.Create);
  L.Info('no console: ação');
  L.RemoveTarget(L.FileLog);
  Check('sem o arquivo', L.FileLog = nil);
  L.Info('só no console');
  Check('o arquivo parou', Pos('só no console', Content(Folder + 'destinos.log')) = 0);
  L.Free;
end;

procedure TestBadFolder;
begin
  Touch('arquivo');
  L := TCraftLog.Create(Folder + 'arquivo/x.log');
  L.Info('perdido');
  Check('pasta impossível não derruba', L.LastError <> '');
  L.Free;
end;

procedure TestSpeed;
var
  Start: QWord;
  i: Integer;
begin
  L := TCraftLog.Create(Folder + 'rapido.log');
  Start := GetTickCount64;
  for i := 1 to 20000 do
    L.Info('linha %d', [i]);
  WriteLn('       20000 registros em ', GetTickCount64 - Start, ' ms');
  L.Free;
end;

procedure Clean(const aFolder: string);
var
  Found: TSearchRec;
begin
  if FindFirst(aFolder + '*', faAnyFile, Found) = 0 then
  repeat
    if Found.Attr and faDirectory = 0 then
      DeleteFile(aFolder + Found.Name);
  until FindNext(Found) <> 0;
  FindClose(Found);
end;

begin
  Folder := ExtractFilePath(ParamStr(0)) + 'log-teste' + PathDelim;
  Clean(Folder + 'sub' + PathDelim);
  Clean(Folder);
  ForceDirectories(Folder);
  TestLevels;
  TestText;
  TestSize;
  TestHeld;
  TestDaily;
  TestCopies;
  TestThreads;
  TestException;
  TestTargets;
  TestBadFolder;
  TestSpeed;
  Check('o log do programa está pronto', Log.FileLog.FileName <> '');
  WriteLn(Failures, ' falha(s)');
  Halt(Ord(Failures > 0));
end.
