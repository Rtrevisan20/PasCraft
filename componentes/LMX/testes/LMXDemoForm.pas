unit LMXDemoForm;

{$mode objfpc}{$H+}

interface

uses
  Classes, LMX.Controls, LMX.ExtCtrls, LMX.Forms, LMX.StdCtrls;

type
  TDemoForm = class(TLMXForm)
    PanelCard: TLMXPanel;
    LabelName: TLMXLabel;
    EditName: TLMXEdit;
    ButtonOk: TLMXButton;
    LabelResult: TLMXLabel;
    procedure ButtonOkClick(ASender: TObject);
  end;

implementation

{$R *.lfm}

procedure TDemoForm.ButtonOkClick(ASender: TObject);
begin
  LabelResult.Caption := 'Olá, ' + EditName.Text + '!';
end;

end.
