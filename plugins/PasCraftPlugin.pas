unit PasCraftPlugin;

{$mode objfpc}{$H+}

{
  Conversa com o PasCraft, para plugins escritos em Pascal.

  SPDX-License-Identifier: MIT

  A IDE compila o plugin e põe esta unit no caminho: basta usá-la. Um plugin acrescenta os
  comandos dele com AddCommand e chama RunPlugin, que só volta quando a IDE fecha.
}

interface

uses
  Classes, SysUtils, fpjson, jsonparser;

type
  { O que estava na tela quando a pessoa escolheu o comando }
  TPasCraftContext = record
    FileName: String;
    Text: String;
    Selection: String;
    Line: Integer;
    Column: Integer;
  end;

  TPasCraftCommand = procedure(const AContext: TPasCraftContext);

  { AEvent: 'start', 'project', 'saved' ou 'built'. AData traz os outros campos. }
  TPasCraftEvent = procedure(const AEvent: String; AData: TJSONObject);

var
  OnEvent: TPasCraftEvent = nil;

procedure AddCommand(const ATitle: String; ACommand: TPasCraftCommand);
procedure RunPlugin;

{ Trocam o arquivo ou a seleção do comando em andamento. As linhas podem terminar em
  LineEnding. Sem uma seleção, ReplaceSelection escreve no cursor. Se a pessoa mudou o código nesse meio-tempo, a IDE não troca nada. }
procedure ReplaceText(const AText: String);
procedure ReplaceSelection(const AText: String);

procedure ShowStatus(const AText: String);
{ Uma linha no painel de mensagens. ASeverity: 'info', 'warning' ou 'error'. }
procedure AddMessage(const AText: String; const ASeverity: String = 'info';
  const AFile: String = ''; ALine: Integer = 0; AColumn: Integer = 1);
procedure OpenFile(const AFile: String; ALine: Integer = 0; AColumn: Integer = 1);
procedure SaveAll;
procedure CompileProject;
procedure RunProject;

implementation

type
  TItem = record
    Title: String;
    Command: TPasCraftCommand;
  end;

var
  Items: array of TItem;

procedure Send(AData: TJSONObject);
begin
  try
    WriteLn(AData.AsJSON);
    Flush(Output);
  finally
    AData.Free;
  end;
end;

procedure AddCommand(const ATitle: String; ACommand: TPasCraftCommand);
begin
  SetLength(Items, Length(Items) + 1);
  Items[High(Items)].Title := ATitle;
  Items[High(Items)].Command := ACommand;
end;

procedure ReplaceText(const AText: String);
begin
  Send(TJSONObject.Create(['cmd', 'replace', 'text', AText]));
end;

procedure ReplaceSelection(const AText: String);
begin
  Send(TJSONObject.Create(['cmd', 'replace', 'text', AText, 'selection', True]));
end;

procedure ShowStatus(const AText: String);
begin
  Send(TJSONObject.Create(['cmd', 'status', 'text', AText]));
end;

procedure AddMessage(const AText: String; const ASeverity: String; const AFile: String;
  ALine: Integer; AColumn: Integer);
var
  Data: TJSONObject;
begin
  Data := TJSONObject.Create(['cmd', 'message', 'text', AText, 'severity', ASeverity]);
  if AFile <> '' then
  begin
    Data.Add('file', AFile);
    Data.Add('line', ALine);
    Data.Add('column', AColumn);
  end;
  Send(Data);
end;

procedure OpenFile(const AFile: String; ALine: Integer; AColumn: Integer);
begin
  Send(TJSONObject.Create(['cmd', 'open', 'file', AFile, 'line', ALine, 'column', AColumn]));
end;

procedure SaveAll;
begin
  Send(TJSONObject.Create(['cmd', 'save']));
end;

procedure CompileProject;
begin
  Send(TJSONObject.Create(['cmd', 'compile']));
end;

procedure RunProject;
begin
  Send(TJSONObject.Create(['cmd', 'run']));
end;

procedure Handle(AData: TJSONObject);
var
  Event: String;
  Index: Integer;
  Context: TPasCraftContext;
begin
  Event := AData.Get('event', '');
  if Event = 'menu' then
  begin
    Index := StrToIntDef(AData.Get('id', ''), -1);
    if (Index < 0) or (Index > High(Items)) then
      Exit;
    // "file" vem null quando não há arquivo aberto
    Context.FileName := '';
    if AData.Types['file'] = jtString then
      Context.FileName := AData.Strings['file'];
    Context.Text := AData.Get('text', '');
    Context.Selection := AData.Get('selection', '');
    Context.Line := AData.Get('line', 0);
    Context.Column := AData.Get('column', 0);
    Items[Index].Command(Context);
  end
  else if Assigned(OnEvent) then
    OnEvent(Event, AData);
end;

procedure RunPlugin;
var
  List: TJSONArray;
  Line: String;
  Data: TJSONData;
  I: Integer;
begin
  List := TJSONArray.Create;
  for I := 0 to High(Items) do
    List.Add(TJSONObject.Create(['id', IntToStr(I), 'title', Items[I].Title]));
  Send(TJSONObject.Create(['cmd', 'menu', 'items', List]));
  while not EOF(Input) do
  begin
    ReadLn(Input, Line);
    Data := nil;
    try
      try
        Data := GetJSON(Line);
        if Data is TJSONObject then
          Handle(TJSONObject(Data));
      except
        on E: Exception do
          AddMessage(E.Message, 'error');
      end;
    finally
      Data.Free;
    end;
  end;
end;

initialization
  // Tudo é UTF-8, nos dois sentidos
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);
  SetTextCodePage(Input, CP_UTF8);
  SetTextCodePage(Output, CP_UTF8);

end.
