# Reforma da interface — Bloco A (sem motor)

Data: 2026-12-28. Spec de aparência base: `DESIGN.md`. Este doc cobre só o
Bloco A; o motor (`msfrpcd`/RPC) é o Bloco B, num ciclo separado.

## Intenção e porquê

A interface está difícil de usar: os filtros parecem não responder, as abas
Usar e Shell são placeholders sem nenhuma dica de tecla, e o layout não tem
hierarquia. Este ciclo arruma **só a interface**, sobre o catálogo local (já
offline), sem tocar no Metasploit. Entrega rápido as dores de hoje e sem risco;
o motor fica isolado no Bloco B.

## Metas

- Filtros ajustáveis de forma óbvia, por um painel dedicado.
- Dica de teclas no rodapé em **todas** as abas (hoje só Busca/Favoritos têm).
- Melhor hierarquia e respiro, dentro do contrato de cores do `DESIGN.md`.
- Usar e Shell deixam de ser texto morto: viram telas honestas e navegáveis,
  mostrando o que o catálogo permite.
- README com a URL real (`https://github.com/PirataZang/msfscope`).

## Não-metas (ficam pro Bloco B)

- Subir `msfrpcd`, RPC, `check`/`run`, console real, listar sessões.
- Favoritar salvando snapshot completo com options/targets/payloads.

## Anti-metas (seria fracasso)

- Fingir funcionalidade inexistente: campos de options falsos, prompt de shell
  que parece ativo mas não faz nada.
- Adicionar dependência nova.
- Mudar a paleta (o `DESIGN.md` manda nas cores).

## Restrições

- Rust 2024 / ratatui, sem deps novas, `#![forbid(unsafe_code)]`.
- Só as 16 cores do terminal; respeita `NO_COLOR`; vermelho = destaque,
  amarelo = erro. Mínimo 80x24.
- `msf::*` é lógica pura e testada; `ui` só lê `App`. Snapshots `insta` serão
  re-aceitos (a reforma muda as telas de propósito).

## Abordagens consideradas

Decididas com o usuário:

- **Ordem A→B** (escolhida) vs tudo-junto. A→B resolve as dores agora sem
  risco; tudo-junto viraria um PR gigante com o visual refém do motor subir.
- **Painel de filtros dedicado** (escolhido) vs `←/→` troca valor inline. O
  painel mostra todas as opções de cada filtro de uma vez e cabe em 80 colunas
  sem apertar; o inline fica espremido.

## O desenho

### Moldura

- Título: `msfscope` (vermelho) + subtítulo dim à esquerda; contagem de módulos
  à direita. Mantém.
- Faixa de abas: realce mais forte na ativa. As abas que dependem do motor
  (Usar, Resultados, Sessões, Shell) ganham um marcador dim enquanto o motor
  não existe, pra ser honesto que ainda não executam. *(minha decisão; removo
  se poluir o visual.)*
- Rodapé: dica de teclas **por aba**, sempre. Status (quando houver) substitui
  a dica, como já é hoje.

### Filtros — painel dedicado

- A barra de filtros vira uma linha compacta legível com os ativos
  (ex.: `Tipo: exploit · Rank: great`) ou "sem filtros".
- Uma tecla (`t`, mostrada no rodapé) ou clique na barra abre um **painel
  overlay** centralizado:
  - lista os 5 filtros (Tipo, Plataforma, Rank, Check, Ano) com o valor atual;
  - `↑↓` escolhe o filtro, `←→` troca o valor nos dois sentidos ("todos" numa
    ponta), `x` limpa tudo, `Esc`/`Enter` fecha aplicando.
- Aposenta o modelo atual (cursor sublinhado + só `espaço` pra frente), que é o
  que faz parecer que não dá pra mexer.
- `search.rs` não muda: a lógica de filtro está correta (plataforma casa por
  substring minúsculo). Se precisar, só exponho ciclo bidirecional no `App`.

### Aba Usar

Sem motor não há options/targets, então Usar vira a **ficha rica, só-leitura**
do módulo escolhido: cabeçalho, ficha (tipo, rank, check, plataforma, porta,
CVE, autores), descrição original e **referências completas** (não só os CVEs,
como o detalhe de hoje). Banner honesto no topo: preparar e rodar (options,
check, run) chega no Bloco B, quando o motor for ligado. As subabas
Options/Advanced/Payload/Target somem nesta fase (seriam falsas) e voltam no
Bloco B. Rodapé com teclas.

### Aba Shell

Tela honesta: explica que é o console embutido do Metasploit e que liga no
Bloco B. Rodapé com teclas. "Acessar o shell de forma mais simples" de verdade
é o console real do Bloco B; aqui, só o visual e o estado honesto.

### Favoritos / Resultados / Sessões

- Favoritos: segue funcional (lista offline), pega só a reforma visual.
- Resultados e Sessões: estado honesto + rodapé; função no Bloco B.

### README

- Troca `<url-do-repo>` por `https://github.com/PirataZang/msfscope`.

## O que fica pro implementador

- Tecla exata do painel de filtros (provisório `t`), larguras e espaçamento, e
  o visual do overlay (bordas, largura), iterando contra os snapshots `insta`.
