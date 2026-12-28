program PasCraftHost;

{$mode objfpc}{$H+}
{$apptype gui}
{$R PasCraftHost.rc}

{ Processo de design do PasCraft: cria os componentes de verdade fora da tela e responde
  aos comandos da IDE pela entrada e saída padrão. }

uses
  Interfaces, Forms, PasCraftHostMain;

begin
  Application.Initialize;
  Application.ShowMainForm := False;
  StartPasCraftHost;
  Application.Run;
end.
