# msfscope

TUI para buscar, explicar e preparar módulos do Metasploit Framework, sem
decorar nomes de módulo nem ficar lendo `search` no console. Irmão do
[nscope](https://github.com/) (que faz o mesmo para o nmap), com tema vermelho
e escuro.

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
  mesmos filtros da Busca.

As abas **Usar**, **Resultados**, **Sessões** e **Shell** já têm a interface
montada; ligar a execução ao Metasploit é o próximo passo.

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

### A partir do código

```sh
git clone <url-do-repo> msfscope
cd msfscope
cargo install --path .
```

O `cargo install` compila em modo release e copia o binário para
`~/.cargo/bin`. Se esse diretório estiver no seu `PATH` (o `rustup` costuma
deixar), o comando `msfscope` já fica disponível.

### Sem instalar no sistema

Para só compilar e rodar de dentro do repositório:

```sh
cargo run --release
```

## Uso

```sh
msfscope
```

Dentro da TUI:

| Tecla        | O que faz                                        |
| ------------ | ------------------------------------------------ |
| `↑` `↓`      | navega a lista (ou `j` / `k`)                     |
| `/`          | busca por nome, CVE, porta ou serviço            |
| `←` `→`      | escolhe o filtro; `espaço` muda o valor          |
| `f`          | favorita ou desfavorita o módulo                 |
| `Enter`      | abre o módulo escolhido na aba Usar              |
| `x`          | limpa a busca e os filtros                        |
| `Tab`        | próxima aba (`Shift+Tab` volta)                   |
| `q`          | sai (`Ctrl+C` também)                             |

O mouse funciona para clicar nas abas, nos filtros e nas linhas da lista.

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
