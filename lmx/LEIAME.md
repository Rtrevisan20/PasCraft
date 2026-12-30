# LMX, protótipo

Framework visual próprio do PasCraft, sem a LCL, desenhado pelo Skia. É um protótipo: mede o risco, não é para usar em programas.

## Como rodar
```
sh lmx/baixar-skia.sh          # uma vez: a DLL do Skia, 13 MB, fora do Git
cp lmx/libSkiaSharp.dll target/lmx/
sh lmx/compilar.sh LmxDemo     # e LmxBench, LmxTest, LmxSharp
```
No designer: instale `lmx/LMX.lpk` em Pacotes.

## Resultados (30/12/2026, uma máquina, Windows 11, tela em 100%)
- **Texto:** nitidez 1,08 em 100% e 1,04 em 150%; o ClearType do Windows dá 1,09 e 0,97 (`LmxSharp`). Em 150%, a janela recebeu a mensagem de troca de escala, sem uma tela física nessa escala.
- **Acentos:** `ãéôàüçÕ` com as teclas de acento, nos teclados Internacional e ABNT2 (`LmxTest`).
- **Painel de 1920x1080 com sombra:** 0,6 ms para desenhar, 1,1 ms com a cópia para a tela. O da LCL: 18 e 19 ms (`LmxBench`). Tudo pelo processador.
- **Tamanho:** a DLL tem 13,3 MB. `LmxDemo.exe`, sem a LCL, tem 0,3 MB.
- **Designer:** mostra, aninha, arrasta, redimensiona, edita e salva no `.lfm` (`draws_and_moves_lmx_controls`).

## Como está dividido
- `LmxCanvas`: a interface de desenho. Trocar o Skia é escrever outra unit como `LmxCanvasSkia`.
- `LmxSkiaApi`: a ligação com a DLL. `LmxControls` e `LmxWindow`: os controles e a janela.
- `LmxDesign`: o que o designer pede a um controle. A cópia dele está em `host/PasCraftHostForeign.pas`.

## O que falta resolver
- O `LmxTest` travou 2 vezes, com a suíte da IDE rodando junto. Não se repetiu em cerca de 950 execuções, e a causa não é conhecida.
- O formulário do designer ainda é um `TForm`: os controles do LMX aparecem nele, mas um projeto criado assim não os mostra ao rodar. Falta o tipo de projeto com `TLmxWindow`.
- No designer, os controles do LMX ficam sempre na frente dos da LCL, e não mudam de ordem.
- Sem leitor de tela, sem posição da janela de composição (chinês, japonês) e sem escrita da direita para a esquerda.

## Licenças
SkiaSharp: MIT. Skia: BSD de 3 cláusulas. Os textos estão em `licencas` e têm que ir junto com a DLL.
