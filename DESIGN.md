# msfscope — padrão de design

Irmão do nscope para o Metasploit Framework. TUI em Rust/ratatui que busca,
explica e prepara módulos do MSF; a execução é entregue ao `msfconsole`
(abaixo). A navegação e as dicas de tecla são em português; tudo que vem do MSF
(nomes, descrições, options, ranks) fica em inglês, como no msfconsole.

Este arquivo é o contrato de aparência e estrutura. Mudou o padrão, muda aqui
primeiro.

## De onde vêm os dados

- **Catálogo de módulos:** `~/.msf4/store/modules_metadata.json` (~7.300
  módulos), lido direto do disco na partida. Abre sem esperar o MSF.
- **Execução:** entregue ao `msfconsole`. O `Shift+R` na Usar (e o rodar script,
  e a aba Console) suspende a TUI e abre um `msfconsole -q`, passando os comandos
  num `.rc`. O msfscope não fala com o MSF por rede; sessões, jobs e pós-exploração
  ficam no console. Quando o console fecha, a TUI volta.

Decisão: nada de daemon. Um `msfrpcd` próprio foi testado e descartado porque
subir o framework em segundo plano é pesado e frágil, e só uma instância viva
compartilha sessões de qualquer jeito. O `msfconsole` já é esse lugar.

## Cores

Três temas, trocados com `T` e salvos: **ameixa** (padrão, coral sobre roxo
escuro), **lagoa** e **papel** (claro). As telas pedem uma tinta (`Ink`), nunca
um RGB; os valores ficam em `ui/theme.rs`. Só as ilustrações têm cor própria.

| Tinta | Papel |
|---|---|
| `Acc` | foco, tecla, cursor |
| `Hi` | valor em destaque, mensagem do rodapé |
| `Sec` | título de grupo, valor preenchido |
| `Ok` / `Warn` / `Bad` | sucesso, falta algo, falha |
| `Fg` / `Dim` / `Line` | texto, apoio, moldura |
| `Bg` / `Pan` / `Sel` | fundo, barras, linha escolhida |

`COLORTERM` sem truecolor cai para 256 cores. Com `NO_COLOR`, só negrito e
inverso. Estado nunca depende só da cor: há sempre um sinal (`✓ ! · ◆ ◇ ★ ¶`).

### Rank (cor por confiabilidade do módulo)

O MSF guarda rank como número. Mapa fixo:

| nº | nome |
|---|---|
| 600 | excellent |
| 500 | great |
| 400 | good |
| 300 | normal |
| 200 | average |
| 100 | low |
| 0 | manual |

A cor de cada um vem de `theme::rank_ink`.

## Layout

- Mínimo 80x24. Abaixo disso, tela de "janela pequena".
- Cabeçalho (1 linha: workspace, onde se está, hosts marcados) · corpo · rodapé
  (1 linha: modo e ações do momento).
- A partir de 120x36 as seções ficam num menu no topo, um bloco por seção
  (`ui::menu`): número da tecla, contagem, ícone de 10x4 células (`art::MENU`) e
  nome. Só o bloco da seção aberta tem cor, com um brilho que atravessa o ícone;
  a cor é a do grupo (`Acc`, `Sec`, `Hi`, `Ok`). O corpo usa a largura inteira.
  Com `z`, o menu sai da tela. Em janela menor, as seções voltam para o trilho.
- O corpo são três colunas: trilho, lista e detalhe. A partir de 100 colunas
  aparecem juntas, e a que tem foco fica mais larga. Abaixo disso, trilho e
  lista, ou lista e detalhe. `z` amplia a coluna em foco.
- Painéis de canto arredondado; o do foco tem borda em degradê.
- Ilustrações em meio bloco (`▀▄█`, 16x6 células), só quando sobra espaço.
- `ui/canvas.rs` é a única camada que escreve no buffer. Regiões clicáveis vão
  para `app.hits`; a última desenhada fica por cima.

## Navegação

- `→`/`Enter` entra, `←`/`Esc` volta pelo caminho feito, mesmo entre seções.
- No menu do topo, `←` `→` trocam de seção e `↓`/`Enter` entram nela.
- `App::actions()` diz o que dá para fazer agora e alimenta o rodapé e o menu do
  `Espaço`. Um teste garante que toda ação listada responde.

## Seções

```
GERAL      1 Início
MÓDULOS    2 Busca     3 Favoritos
EXECUÇÃO   4 Alvos     5 Usar       6 Scripts   7 Venom
WORKSPACE  8 Console
```

- **Início:** mapa dos hosts do workspace, recentes e contagem do catálogo.
- **Busca / Favoritos:** lista com ano, rank e check; filtros de tipo,
  plataforma, rank, check e ano. Abas do detalhe: `Info · Options · Targets ·
  Refs · Nota`.
- **Usar:** formulário, payload, target e os comandos equivalentes. As options
  vêm de um conjunto comum por tipo de módulo, e a tela diz isso; confira com
  `show options` no console. `Shift+R` abre o msfconsole já rodando.
- **Scripts:** arquivos `.rc` em `Documentos/msfscope/scripts`.
- **Venom:** formulário do `msfvenom` (payload, LHOST, LPORT, formato, encoder,
  saída). Monta o argv em `msf::venom` (puro, testado); `y` copia a linha e
  `Shift+R` roda o `msfvenom` sem shell (argv direto, sem aspas pra errar).
- **Hosts:** cadastrados à mão, por workspace. Marcar preenche o `RHOSTS`.
- **Console:** abre o `msfconsole` com `Enter`. É lá que ficam jobs, sessões e a
  pós-exploração (`jobs`, `sessions -i <id>`).

## Limites assumidos

- Descrições de módulo só existem em inglês: mostradas no original, com a
  camada de explicação em português por cima.
- ~metade dos módulos não tem data de disclosure: aparecem com `—`.
- Fora desta versão: dados do banco do Metasploit (hosts, services, vulns,
  creds); os Alvos ainda são cadastrados à mão.

## Regra de dependência (herdada do nscope)

`msf::*` é lógica pura, sem rede nem processo, e tem teste unitário. `ui` só lê
`App`. Só `main` toca processo/terminal (abre o `msfconsole`). `store` guarda os
arquivos do usuário. Testes de tela por snapshot (`insta`).
