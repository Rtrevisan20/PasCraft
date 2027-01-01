program LMXDemo;

{$mode objfpc}{$H+}
{$apptype gui}
{$R LMXDemo.rc}

{ A janela do protótipo: sem LCL }

uses
  LMX.Forms, LMXDemoForm;

var
  Form: TDemoForm;

begin
  Application.Initialize;
  Application.CreateForm(TDemoForm, Form);
  Application.Run;
end.
