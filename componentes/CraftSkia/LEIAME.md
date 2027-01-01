# CraftSkia

Desenho em Pascal, sem nenhuma DLL: retângulos arredondados, linhas, sombras, recortes, opacidade e texto com ClearType. É o que desenha o [LMX](../LMX/LEIAME.md), e serve também em qualquer outro programa.

O resultado segue o do [Skia](https://skia.org), do Google, mas não é uma tradução dele: tem só o que o LMX usa. Funciona no Windows, em 32 e 64 bits, e no Linux em 64 bits.

## Como usar
A biblioteca vem com a IDE: basta o `uses`. O desenho vai para uma imagem na memória, com 32 bits por ponto.

```pascal
uses CraftSkia;

var
  Pontos: array[0..400 * 200 - 1] of Cardinal;
  Tela: TSkiaCanvas;
begin
  Tela := TSkiaCanvas.Create(@Pontos, 400, 200, 400 * 4, 1); // 1: a escala da tela
  try
    Tela.Clear($FFF3F3F3);
    Tela.Shadow(SkiaRect(20, 24, 380, 180), 8, 16, $40000000);
    Tela.FillRound(SkiaRect(20, 20, 380, 176), 8, $FFFFFFFF);
    Tela.DrawText('Olá', 40, 60, SkiaFont('Segoe UI', 20), $FF202020);
  finally
    Tela.Free;
  end;
end;
```

As cores são `$AARRGGBB`. `SaveOpacity` deixa transparente tudo o que vier até o `Restore`.

## Como está dividido
- `CraftSkia`: as formas e o texto.
- `CraftSkia.Fonts`: acha as fontes do sistema e lê os arquivos `.ttf` e `.ttc`.
- `CraftSkia.Hints`: executa os ajustes que a própria fonte traz, para as letras pequenas saírem nítidas.

## Limites
- Sem imagens, degradês, curvas livres, PDF e SVG. Entram quando um controle precisar.
- As fontes `.otf` com contorno CFF não são lidas, e outra entra no lugar.
- As letras de um emoji ou do árabe não se juntam.
- Use em uma thread só: as letras já desenhadas ficam guardadas em uma lista comum.

## Testes
`testes/TesteCraftSkia.lpr` confere os desenhos, o texto e fontes com defeito, em qualquer sistema.

## Licença
MIT, em `LICENSE`.
