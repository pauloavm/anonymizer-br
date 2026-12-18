# Como contribuir

Obrigado por ajudar! Este projeto é de código aberto sob a licença [MIT](LICENSE).

## Antes de começar

- Procure nas [issues](https://github.com/pauloavm/anonymizer-br/issues) se o assunto já foi discutido.
- Para mudanças grandes, abra uma issue antes, para alinharmos a ideia.
- **Nunca envie dados pessoais reais** (em issues, PRs, testes ou capturas de tela). Use dados fictícios.

## Ambiente

```bash
cargo test -p anon_core     # roda os testes do núcleo
```

O núcleo (`core/`) não depende de interface gráfica e compila em qualquer sistema. O app (`src-tauri/`)
precisa das dependências do Tauri; veja o [README](README.md#compilar-a-partir-do-código).

## Pull requests

1. Faça um fork e crie uma branch a partir da `master`.
2. Mantenha a mudança pequena e focada em um assunto.
3. Adicione ou ajuste testes em `core/src/*` (testes unitários) ou `core/tests/e2e.rs` (arquivos reais).
4. Rode `cargo test -p anon_core` e `cargo fmt` antes de enviar.
5. Descreva o que mudou e por quê.

## Ideias bem-vindas

- Novos tipos de dado brasileiros (CNH, título de eleitor, PIS, placa de veículo).
- Mais formatos de arquivo (por exemplo, Parquet).
- Melhoria na detecção de colunas e na detecção de nomes em texto livre.
- Tradução da interface.
- Assinatura digital do instalador.

## Regras de comportamento

Seja respeitoso e construtivo. Críticas são sobre o código, não sobre as pessoas.
