# msfscope — padrão de design

Irmão do nscope para o Metasploit Framework. TUI em Rust/ratatui que busca,
explica e prepara módulos do MSF (a execução depende do motor, abaixo). A navegação e as dicas de tecla são em
português; tudo que vem do MSF (nomes, descrições, options, ranks) fica em
inglês, como no msfconsole.

Este arquivo é o contrato de aparência e estrutura. Mudou o padrão, muda aqui
primeiro.

## De onde vêm os dados

- **Catálogo de módulos:** `~/.msf4/store/modules_metadata.json` (~7.300
  módulos), lido direto do disco na partida. Abre sem esperar o MSF.
- **Motor:** `msfrpcd` local, falado por MessagePack sobre HTTP. O console RPC
  (`console.*`) é o msfconsole de verdade: `use`, `set`, `check`, `run` passam
  por ele, então o formulário, os resultados e o shell compartilham a mesma
  sessão e as mesmas regras de aspas.
- **Metadados do formulário:** `module.info` e `module.options` (tipo,
  obrigatório, padrão, descrição, enum, targets, payload padrão).

## msfrpcd (planejado, ainda não ligado)

- Sobe sob demanda na primeira vez que o app precisa do motor, não na partida.
- Escuta só em `127.0.0.1`, porta efêmera, SSL desligado (loopback), `-f`.
- Usuário `msf`, senha aleatória por sessão passada por variável de ambiente
  (`MSF_RPC_PASS`), nunca na linha de comando.
- O app mata o processo que subiu ao sair (inclusive em pânico e Ctrl+C).
- Enquanto sobe (~3s), a aba mostra "subindo o motor do Metasploit...". A Busca
  e os Favoritos não dependem dele e já funcionam.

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
EXECUÇÃO   4 Alvos     5 Usar       6 Scripts   7 Jobs
WORKSPACE  8 Sessões   9 Console
```

- **Início:** mapa dos hosts do workspace, recentes e contagem do catálogo.
- **Busca / Favoritos:** lista com ano, rank e check; filtros de tipo,
  plataforma, rank, check e ano. Abas do detalhe: `Info · Options · Targets ·
  Refs · Nota`.
- **Usar:** formulário, payload, target e os comandos equivalentes. Enquanto não
  há motor, as options vêm de um conjunto comum por tipo, e a tela diz isso.
- **Scripts:** arquivos `.rc` em `Documentos/msfscope/scripts`.
- **Hosts:** cadastrados à mão, por workspace. Marcar preenche o `RHOSTS`.
- **Jobs / Sessões / Console:** esperam o motor e dizem isso na tela. Nenhum
  dado de exemplo.

## Limites assumidos

- Descrições de módulo só existem em inglês: mostradas no original, com a
  camada de explicação em português por cima.
- ~metade dos módulos não tem data de disclosure: aparecem com `—`.
- Fora desta versão: gerador do msfvenom e dados do banco do Metasploit
  (services, vulns, creds).

## Regra de dependência (herdada do nscope)

`msf::*` (exceto `rpc` e o launcher) é lógica pura, sem rede nem processo, e
tem teste unitário. `ui` só lê `App`. Só `rpc`, o launcher do `msfrpcd` e
`main` tocam processo/rede/terminal. `store` guarda os arquivos do usuário. Testes de tela por snapshot (`insta`).
