# Anonimizador BR

[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg)](LICENSE)
[![Baixar para Windows](https://img.shields.io/badge/baixar-Windows-0078D6.svg)](https://github.com/pauloavm/anonymizer-br/releases/latest)

Aplicativo de desktop, gratuito e de código aberto, que **anonimiza dados de planilhas, CSV, JSON e textos
antes de você alimentar uma IA**. Troca dados reais por valores falsos do mesmo formato, **offline**,
e **nunca altera o arquivo original**: o resultado é gravado em um arquivo novo
(`nome.anonimizado.ext`) na mesma pasta.

![Tela do Anonimizador BR](docs/screenshot.png)

*A imagem usa dados fictícios de demonstração.*

## Download (Windows)

1. Abra a página de [**Releases**](https://github.com/pauloavm/anonymizer-br/releases/latest).
2. Em **Assets**, baixe o arquivo `.exe` (instalador). O `.msi` é uma alternativa para instalação corporativa.
3. Dê dois cliques no arquivo baixado e siga o assistente.
4. Abra **Anonimizador BR** pelo Menu Iniciar.

**Requisitos:** Windows 10 ou 11, 64 bits. Não precisa de internet nem de Python instalado: o instalador já
traz o que o app usa para reconhecer nomes.

> **Aviso do Windows (SmartScreen):** o instalador ainda não é assinado digitalmente, então o Windows pode
> mostrar "O Windows protegeu o computador". Clique em **Mais informações** e depois em
> **Executar assim mesmo**. Você pode conferir a integridade do arquivo com o `SHA256SUMS.txt` da mesma página:
>
> ```powershell
> Get-FileHash .\Anonimizador*.exe -Algorithm SHA256
> ```
>
> O resultado deve ser igual ao valor listado em `SHA256SUMS.txt`.

**Para desinstalar:** *Configurações > Aplicativos > Aplicativos instalados > Anonimizador BR > Desinstalar*.

## Como usar

1. Clique em **Escolher arquivo** e selecione o CSV, a planilha, o JSON ou o texto.
2. O app mostra os campos encontrados, com a sugestão de tratamento e uma prévia do **antes → depois**.
3. Revise cada campo. Você pode mudar o tipo, a ação e o formato do número.
4. Clique em **Gerar arquivo anonimizado**. O novo arquivo aparece ao lado do original.

## O que faz

- **Formatos:** CSV/TSV (detecta `;` `,` tab e `|`, inclusive Windows-1252), Excel (`xlsx`, `xls`, `xlsm`, `ods`, todas as abas),
  JSON, JSONL, Markdown e texto. Planilhas são gravadas como `.xlsx`.
- **Identifica campos** pelo nome da coluna e pelo conteúdo: nome, CPF, CNPJ, RG, e-mail, telefone, CEP,
  endereço, data de nascimento, cartão e IP. CPF, CNPJ e cartão são validados pelos dígitos verificadores.
- **Valores falsos no mesmo formato:** um CPF falso continua sendo um CPF válido, com a mesma pontuação.
  O mesmo valor sempre vira o mesmo substituto, o que preserva as relações entre colunas e tabelas.
- **Valores numéricos e financeiros:** variação discreta (padrão de 0,3% a 4%, ajustável).
  `R$ 758,54` vira algo como `R$ 755,85`. Negativos continuam negativos, e as casas decimais e o
  prefixo ou sufixo (`R$`, `%`, parênteses) são mantidos.
- **Vírgula ou ponto:** detecta por coluna se o decimal é vírgula (`1.234,56`) ou ponto (`1,234.56`),
  inclusive casos ambíguos como `1.234`, e escreve no mesmo formato. Dá para ajustar manualmente.
- **Outras ações:** mascarar (`****`), código hash irreversível ou manter o campo.
- **Reconhecimento de nomes em texto livre** (opcional, usa Python com spaCy/Presidio em português).
  Sem Python, o app funciona só com regras (nome da coluna e padrões).

## Limitações e privacidade

- A detecção automática **não é perfeita**. Sempre revise os campos antes de gerar o arquivo e confira o
  resultado antes de compartilhar com uma IA ou com terceiros.
- Os dados nunca saem do seu computador: o app não faz conexões de rede ao processar arquivos.
- A anonimização usa uma semente aleatória a cada execução e **não guarda mapeamento** entre o valor real e o falso,
  então não é reversível.
- Valores numéricos variados mantêm a ordem de grandeza. Não use essa opção se a ordem de grandeza exata
  for sensível.
- O app ajuda a reduzir o risco, mas **não é uma garantia de conformidade com a LGPD**. A responsabilidade
  pela avaliação jurídica é de quem usa.

## Estrutura do projeto

| Pasta | Conteúdo |
|---|---|
| `core/` | Biblioteca Rust (`anon_core`): detecção, números, valores falsos, leitura e gravação. Tem testes. |
| `src-tauri/` | Aplicativo [Tauri](https://tauri.app) (comandos Rust e configuração do instalador). |
| `ui/` | Interface (HTML/JS puro, sem dependências externas). |
| `python/` | `ner_sidecar.py`: reconhecimento opcional de nomes. |
| `scripts/` | `prepare_python.ps1`: embute um Python offline no instalador. |

## Compilar a partir do código

Requisitos no Windows: [Rust](https://rustup.rs) (MSVC) e o
[Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) com *Desenvolvimento para desktop com C++*.
Prefira uma pasta fora do OneDrive, porque a pasta `target/` ocupa gigabytes.

```powershell
cargo test -p anon_core                         # testes do núcleo
cargo install tauri-cli --version "^2" --locked # uma vez
cd src-tauri
cargo tauri dev                                 # abre o app para testar
cargo tauri build --bundles nsis                # gera o instalador .exe em target\release\bundle\nsis
```

Para embutir o Python no instalador (opcional), rode antes do build, na raiz do projeto:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\prepare_python.ps1
```

No Linux é preciso instalar `libwebkit2gtk-4.1-dev` e as bibliotecas GTK para compilar o app.

## Publicar uma nova versão (mantenedores)

O instalador é gerado pelo GitHub Actions. Para publicar uma versão, atualize o número em
`src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` e `core/Cargo.toml`, e crie a tag:

```bash
git tag v0.2.0
git push origin v0.2.0
```

O workflow [Instalador Windows](.github/workflows/build-windows.yml) roda os testes, monta o instalador e
cria a Release com o `.exe`, o `.msi` e o `SHA256SUMS.txt`.

Também dá para rodá-lo manualmente em *Actions > Instalador Windows > Run workflow*. Marque **Publicar uma
Release** e informe a versão (por exemplo, `v0.2.0`) para publicar sem criar a tag à mão. Sem marcar,
ele só gera o instalador como artefato do build.

## Contribuir

Contribuições são bem-vindas. Veja o [CONTRIBUTING.md](CONTRIBUTING.md). Para relatar um problema, abra uma
[issue](https://github.com/pauloavm/anonymizer-br/issues/new/choose). **Nunca anexe arquivos com dados reais.**

## Licença

[MIT](LICENSE) © 2026 Paulo Munhoz
