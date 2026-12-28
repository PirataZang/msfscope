# msfscope — padrão de design

Irmão do nscope para o Metasploit Framework. TUI em Rust/ratatui que busca,
explica e executa módulos do MSF. A navegação e as dicas de tecla são em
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

## msfrpcd

- Sobe sob demanda na primeira vez que o app precisa do motor, não na partida.
- Escuta só em `127.0.0.1`, porta efêmera, SSL desligado (loopback), `-f`.
- Usuário `msf`, senha aleatória por sessão passada por variável de ambiente
  (`MSF_RPC_PASS`), nunca na linha de comando.
- O app mata o processo que subiu ao sair (inclusive em pânico e Ctrl+C).
- Enquanto sobe (~3s), a aba mostra "subindo o motor do Metasploit...". A Busca
  e os Favoritos não dependem dele e já funcionam.

## Cores (o oposto do nscope: vermelho e tons escuros)

Só as 16 cores do terminal, como no nscope. Com `NO_COLOR`, só negrito/inverso.

| Papel | Cor |
|---|---|
| destaque / acento (`accent`) | vermelho **bold** |
| seleção (`selected`) | fundo vermelho, texto preto |
| aba ativa (`tab_on`) | seleção + bold |
| valor preenchido (`value`) | branco |
| nome de option / flag (`flag`) | magenta |
| programa / sucesso (`ok`) | verde |
| aviso (`warn`) | amarelo |
| erro (`err`) | amarelo **bold** (reservado p/ falha; o vermelho é só acento) |
| borda / apagado (`dim`) | cinza escuro |

Regra que herda do nscope: erro **não** usa a cor de destaque. Como o destaque
agora é vermelho, erro vira amarelo bold, para os dois não se confundirem.

### Rank (cor por confiabilidade do módulo)

O MSF guarda rank como número. Mapa fixo:

| nº | nome | cor |
|---|---|---|
| 600 | excellent | verde bold |
| 500 | great | verde |
| 400 | good | branco |
| 300 | normal | cinza |
| 200 | average | amarelo |
| 100 | low | amarelo escuro |
| 0 | manual | cinza escuro |

## Layout (igual ao nscope)

- Mínimo 80x24. Abaixo disso, tela de "janela pequena".
- Título (1 linha) · abas (1) · subabas quando houver (0/1) · corpo (resto) ·
  rodapé de dicas (1).
- Duas colunas no corpo a partir de 80 colunas: lista à esquerda (38–50 col.),
  detalhe à direita.
- Tabela chave/valor com `kv_lines`; títulos de seção em CAIXA ALTA com `heading`.
- Regiões clicáveis registradas em `app.hits` (mouse opcional, como no nscope).

## Abas

```
1 Busca   2 Favoritos   3 Usar   4 Resultados   5 Sessões   6 Shell   7 Ajuda
```

- **Busca:** lista do cache local. Cada linha: estado de favorito, nome, data
  (ano ou `—`), rank (colorido), check (✓/—). Filtros: tipo, plataforma, rank,
  check, ano. Busca casa nome, descrição, CVE, porta, serviço. Detalhe à
  direita explica em português o que o tipo/rank/check significam e o risco
  (travar o alvo, rastros em log), com a descrição original em inglês embaixo.
- **Favoritos:** mesma tela e filtros, só os módulos salvos em disco.
- **Usar:** subabas `Options · Advanced · Payload · Target · Info`. Campos
  montados de `module.options` com tipo e padrão. Valida obrigatórios. Mostra o
  comando equivalente (`use …` / `set …`). `c` = check, `r` = run.
- **Resultados:** histórico de execuções da sessão (saída do console, situação,
  sessões abertas). `s` salva em Markdown.
- **Sessões:** `session.list`; abrir interação (vai pro Shell), encerrar.
- **Shell:** console do MSF embutido. `Tab` completa via `console.tabs`. O
  `use`/`set` do formulário valem aqui (mesma sessão).

## Limites assumidos

- Descrições de módulo só existem em inglês: mostradas no original, com a
  camada de explicação em português por cima.
- ~metade dos módulos não tem data de disclosure: aparecem com `—`.
- Fora desta versão: gerador do msfvenom e telas de banco (hosts/creds), que
  seguem acessíveis pelo Shell.

## Regra de dependência (herdada do nscope)

`msf::*` (exceto `rpc` e o launcher) é lógica pura, sem rede nem processo, e
tem teste unitário. `ui` só lê `App`. Só `rpc`, o launcher do `msfrpcd` e
`main` tocam processo/rede/terminal. Testes de tela por snapshot (`insta`).
