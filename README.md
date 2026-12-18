# Anonimizador BR

Aplicativo de desktop (Rust + Tauri) que anonimiza dados de planilhas, CSV, JSON e textos
antes de alimentar uma IA. **Funciona offline** e **nunca altera o arquivo original**: o resultado
vai para um arquivo novo (`nome.anonimizado.ext`) na mesma pasta.

## O que faz

- **Formatos:** CSV/TSV (detecta `;` `,` tab `|` e codificação Windows-1252), Excel (xlsx, xls, xlsm, ods; todas as abas),
  JSON, JSONL, Markdown e texto.
- **Identifica campos** pelo nome da coluna e pelo conteúdo: nome, CPF e CNPJ (com validação dos dígitos), RG, e-mail,
  telefone, CEP, endereço, data de nascimento, cartão (Luhn), IP e valores numéricos/financeiros.
- **Valores falsos no mesmo formato:** CPF falso continua um CPF válido com a mesma pontuação; o mesmo valor
  sempre vira o mesmo substituto, preservando relações entre tabelas.
- **Valores numéricos:** variação discreta (padrão 0,3% a 4%), configurável. `R$ 758,54` vira algo como `R$ 755,85`.
  Negativos continuam negativos, as casas decimais e o prefixo/sufixo (`R$`, `%`, parênteses) são mantidos.
- **Vírgula ou ponto:** detecta por coluna se o decimal é vírgula (`1.234,56`) ou ponto (`1,234.56`), inclusive
  casos ambíguos como `1.234`, e reescreve no mesmo formato. Pode ser ajustado manualmente.
- **Outras ações:** mascarar (`****`), código hash irreversível, ou manter.
- **Python opcional:** reconhece nomes em texto livre (spaCy/Presidio em português). Sem Python, o app segue
  funcionando só com regras.

## Estrutura

| Pasta | Conteúdo |
|---|---|
| `core/` | Biblioteca Rust (`anon_core`): detecção, números, valores falsos, leitura/gravação. Tem testes. |
| `src-tauri/` | Aplicativo Tauri (comandos Rust + configuração do instalador). |
| `ui/` | Interface (HTML/JS puro, sem internet). |
| `python/` | `ner_sidecar.py`: reconhecimento de nomes (opcional). |
| `scripts/prepare_python.ps1` | Embute um Python offline no instalador. |

## Desenvolvimento

```bash
cargo test -p anon_core          # testes do núcleo
cargo install tauri-cli --version "^2"
cd src-tauri && cargo tauri dev  # abre o app (Linux precisa de libwebkit2gtk-4.1-dev)
```

## Instalador Windows

O workflow `.github/workflows/build-windows.yml` gera o `.exe` (NSIS) e o `.msi`. Ele embute o Python
com as bibliotecas e o modelo de português, então a instalação não precisa de internet.
O desinstalador aparece em *Configurações > Aplicativos* e remove tudo, inclusive o Python embutido.

Para gerar: Actions > *Instalador Windows* > *Run workflow*.

## Observações de privacidade

- Detecção automática não é perfeita: **revise os campos** na tela antes de gerar o arquivo.
- A anonimização por valor falso é pseudonimização determinística por semente aleatória a cada execução;
  não há arquivo de mapeamento, então a operação não é reversível.
- Valores numéricos variados mantêm a ordem de grandeza; não são adequados quando a ordem de grandeza exata for sensível.
