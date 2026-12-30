<div align="center">

<img src="assets/msfscope.png" alt="msfscope" width="420">

# msfscope

TUI para buscar, explicar e preparar módulos do Metasploit sem decorar nome de
módulo nem ficar lendo `search` no console.

![Rust 1.88+](https://img.shields.io/badge/Rust-1.88%2B-ce422b?logo=rust&logoColor=white)
![ratatui](https://img.shields.io/badge/TUI-ratatui-4fb8ab)
![Licença MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-8c7a96)

</div>

Lê o catálogo local do Metasploit, explica em português o que cada módulo faz e
abre um `msfconsole` com o `use`, os `set` e o `run` já aplicados. Irmão do
[nscope](https://github.com/) (que faz o mesmo para o nmap).

A navegação e as dicas de tecla são em português. Tudo que vem do Metasploit
(nomes de módulo, descrições, options, ranks) fica em inglês, igual ao
msfconsole.

## O que já dá para fazer

- **Busca**: lê o catálogo local de módulos do Metasploit e abre na hora. Cada
  linha mostra nome, ano do disclosure, rank (colorido pela confiabilidade) e
  se o módulo tem `check`. A busca casa nome, CVE, porta e serviço, com filtros
  de tipo, plataforma, rank, check e ano. O painel ao lado explica em português
  o que o tipo, o rank e o check significam, com a descrição original embaixo.
- **Favoritos**: marque um módulo com `f` e ele fica salvo em disco, com os
  mesmos filtros da Busca. `n` escreve uma nota no módulo.
- **Usar**: o `RHOSTS` é o primeiro campo; `Enter` nele digita o alvo ali mesmo,
  sem sair da tela (ou use `m` para marcar alvos salvos). Preencha o resto, e
  rode com `Shift+R`: o msfscope abre um `msfconsole` de verdade com o `use`, os
  `set` e o `run` já aplicados e te deixa no prompt para ver e interagir; quando
  você sai do console (`exit`), volta para o msfscope sem fechar nada. `c` faz o
  mesmo com `check`. `y` copia os comandos em vez de rodar. O `PAYLOAD` fica
  vazio de propósito: assim o msfconsole usa o padrão do próprio exploit (com o
  arch certo); escolha outro na aba Payload se quiser. `p` faz um `setg`. As
  options são um conjunto comum por tipo de módulo; confira com `show options`.
  Com um `PAYLOAD` escolhido, `v` abre o [venomscope](https://github.com/) já na
  tela Gerar com esse payload e o LHOST/LPORT preenchidos, para gerar o arquivo
  com o `msfvenom` sem redigitar nada. Precisa do `venomscope` no PATH
  (`cargo install --path ../venomscope`).
- **Scripts**: `s` em Usar abre um modal para dar o nome do `.rc` (já sugere um) e
  guarda os comandos nele; repetir um nome acrescenta ao arquivo. A tela Scripts
  mostra o arquivo e copia a linha `msfconsole -q -r` que o executa.
- **Alvos**: cadastre alvos por workspace e marque com `m` os que vão para o
  `RHOSTS` da tela Usar.

- **Console**: abre o `msfconsole` com `Enter`. É lá que roda o que você preparou
  e onde ficam jobs e sessões: use `jobs` para os módulos em segundo plano e
  `sessions -i <id>` para entrar numa sessão aberta.

Tudo é salvo em `Documentos/msfscope`, em arquivos de texto.

## Requisitos

- [Rust](https://rustup.rs) 1.88 ou mais novo (`rustup` instala o `cargo`).
- O [Metasploit Framework](https://www.metasploit.com) instalado, para o
  catálogo de módulos.

O msfscope lê o catálogo de
`~/.msf4/store/modules_metadata.json`. Esse arquivo é gerado pelo próprio
Metasploit na primeira vez que você abre o console:

```sh
msfconsole -q -x exit
```

Espere ele terminar de indexar (pode levar um ou dois minutos na primeira vez).
Sem esse arquivo, a Busca abre vazia e avisa.

## Instalação

Com o [Rust](https://rustup.rs) instalado (1.88 ou mais novo), um comando compila e instala:

```sh
cargo install --git https://github.com/PirataZang/msfscope --locked
```

A compilação leva um ou dois minutos. O executável fica em `~/.cargo/bin/msfscope`; se esse diretório está no seu `PATH` (o `rustup` costuma deixar), o comando `msfscope` já funciona.

### Atualizar e desinstalar

| | Comando |
|---|---|
| Atualizar para a versão mais nova | `cargo install --git https://github.com/PirataZang/msfscope --locked --force` |
| Desinstalar | `cargo uninstall msfscope` |

### Sem instalar no sistema

Para compilar e rodar de dentro do repositório:

```sh
git clone https://github.com/PirataZang/msfscope
cd msfscope
cargo run --release
```

## Uso

```sh
msfscope
```

Dentro da TUI:

| Tecla             | O que faz                                          |
| ----------------- | -------------------------------------------------- |
| `→` ou `Enter`    | entra na próxima coluna                            |
| `←` ou `Esc`      | volta por onde você veio                           |
| `↑` `↓`           | move ou rola (ou `j` / `k`)                        |
| `1` a `9`         | pula para a seção (`Tab` vai para a próxima)       |
| `←` `→` no menu   | troca de seção; `↓` ou `Enter` entra               |
| `Espaço`          | lista o que dá para fazer naquele momento          |
| `Ctrl+P` ou `:`   | vai direto a um módulo, seção, workspace ou tema   |
| `/`               | busca por nome, CVE, porta ou serviço              |
| `t` `x` `o`       | filtros, limpar, ordenar                           |
| `f` `n`           | favorita e anota o módulo                          |
| `[` `]`           | troca a aba do detalhe                             |
| `y` `s` `p`       | em Usar: copia, guarda no script, `setg`           |
| `R` `c`           | em Usar: roda (ou `check`) no msfconsole            |
| `m` `a` `n` `d`   | em Alvos: marca um, marca todos, cria, remove      |
| `w`               | troca de workspace                                 |
| `z`               | amplia a coluna em foco                            |
| `T`               | troca o tema (ameixa, lagoa, papel)                |
| `?`               | ajuda                                              |
| `q` ou `Ctrl+C`   | sai                                                |

A busca aceita os operadores do msfconsole: `type:`, `platform:`, `cve:`,
`port:`, `rank:` e `name:`. Exemplo: `type:exploit cve:2017 smb`.

O mouse funciona nas seções, listas, abas e dicas do rodapé. As cores pedem um
terminal truecolor; sem ele, o msfscope usa 256 cores, e com `NO_COLOR`, nenhuma.

Linha de comando:

```sh
msfscope --version
msfscope --help
```

## Segurança

Use só em sistemas seus ou com autorização por escrito. O msfscope lê o
catálogo de módulos e monta a interface; ele não dispara exploits nem envia
comandos ao Metasploit.

## Licença

MIT.
