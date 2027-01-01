# LMX, protótipo

Framework visual próprio do PasCraft, sem a LCL, desenhado pelo Skia. Ainda é um protótipo, com poucos controles.

## Projetos
Em **Novo projeto**, há dois tipos de aplicativo com janelas, e eles não se misturam:
- **Aplicativo com janelas:** só a LCL. A paleta não mostra o LMX.
- **Aplicativo com janelas (LMX):** só o LMX. A paleta mostra só os controles dele, e a IDE põe a `libSkiaSharp.dll` ao lado do programa. Não precisa instalar pacote. Só 64 bits.

## Como rodar
```
sh lmx/baixar-skia.sh          # uma vez: a DLL do Skia, 13 MB, fora do Git
mkdir -p target/temp/lmx && cp lmx/libSkiaSharp.dll target/temp/lmx/
sh lmx/compilar.sh LmxDemo     # e LmxBench, LmxTest, LmxSharp
```
O `LmxGridTest` confere a grade e o texto, e precisa também de `-Fucomponentes/CraftDAC`.

## Grade
`TLmxDBGrid`, na unit `LmxDBGrid`: escolha o `DataSource`. Com `Columns` vazia, ela mostra todos os campos. No designer, um `TCDQuery` não abre o banco, e os dados aparecem só no programa. Para escolher o campo de uma coluna em uma lista, crie antes os campos com dois cliques na consulta; sem isso, escreva o nome.

Para editar:
- **Enter, F2 ou digitar** abre a célula. Enter termina, Esc desiste, e Tab vai para a próxima já aberta.
- **Sair da linha** grava. Um segundo Esc desfaz a linha inteira. Sair da grade só passa o texto para o campo: quem grava é o `Post` do programa ou a mudança de linha.
- **Insert** põe uma linha, que some se nada for digitado. **Ctrl+Delete** exclui, e pergunta antes se `ConfirmDelete` estiver ligado.
- **Espaço ou um clique na caixa** marca e desmarca um campo booleano.
- Não abrem: a grade ou a coluna com `ReadOnly`, um campo que não se pode mudar, um número automático e um texto com várias linhas. Com `AutoEdit` desligado no `TDataSource`, o programa precisa chamar o `Edit` antes.

## Resultados (30/12/2026, uma máquina, Windows 11, tela em 100%)
- **Texto:** nitidez 1,08 em 100% e 1,04 em 150%; o ClearType do Windows dá 1,09 e 0,97 (`LmxSharp`). Em 150%, a janela recebeu a mensagem de troca de escala, sem uma tela física nessa escala.
- **Acentos:** `ãéôàüçÕ` com as teclas de acento, nos teclados Internacional e ABNT2 (`LmxTest`).
- **Painel de 1920x1080 com sombra:** 0,6 ms para desenhar, 1,1 ms com a cópia para a tela. O da LCL: 18 e 19 ms (`LmxBench`). Tudo pelo processador.
- **Tamanho:** a DLL tem 13,3 MB. `LmxDemo.exe`, sem a LCL, tem 0,3 MB.
- **Designer:** mostra, aninha, arrasta, redimensiona, edita e salva no `.lfm` (`tests/pascraft_lmx.rs`).

## Como está dividido
- `LmxCanvas`: a interface de desenho. Trocar o Skia é escrever outra unit como `LmxCanvasSkia`.
- `LmxSkiaApi`: a ligação com a DLL. `LmxControls` e `LmxForms`: os controles e a janela.
- `LmxDesign`: o que o designer pede a um controle. A cópia dele está em `host/PasCraftHostForeign.pas`.

## O que falta resolver
- O `LmxTest` travou 2 vezes, com a suíte da IDE rodando junto. Não se repetiu em cerca de 950 execuções, e a causa não é conhecida.
- No designer, o formulário é um `TForm` que faz o papel do `TLmxForm`, só com as propriedades que os dois têm. Os controles ainda não mudam de ordem.
- Faltam `ShowModal`, temporizador, menus, caixas de diálogo e os outros controles. Para avisos há o `ShowMessage`.
- Os emojis feitos de várias partes, como as famílias, saem separados, e o árabe sai sem ligar as letras.
- Sem leitor de tela, sem posição da janela de composição (chinês, japonês) e sem escrita da direita para a esquerda.

## Licenças
O LMX: MIT, em `LICENSE`.
SkiaSharp: MIT. Skia: BSD de 3 cláusulas. Os textos estão em `libSkiaSharp.LICENSE.txt`, que a IDE copia junto com a DLL e tem que acompanhar o programa.
