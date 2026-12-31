# Recursos de terceiros

## Desigma e OpenPencil

- **Desigma** — Copyright (c) 2026 Deep Founder and the desigma contributors. Código da [revisão f79d7cf](https://github.com/deepfounder-ai/desigma/tree/f79d7cfb8559869a96b637f69c62e67b3086848e/crates/desigma-diff). Escolhemos a opção MIT da licença dupla MIT OR Apache-2.0. O Imhotep incorpora lib.rs e suite.rs sem alterações em `vendor/desigma-diff/src`, com manifesto local e integração própria no Studio. O executável original do Desigma não é distribuído. [Licença integral](licenses/Desigma-MIT.txt).
- **OpenPencil** — Copyright (c) 2026 Danila Poyarkov and OpenPencil contributors. Parser de Design JSX da [revisão adb01fe](https://github.com/open-pencil/open-pencil/tree/adb01fe78c116e9e8b61d425e38c6bd8942c66ad/packages/design-jsx/src/streaming), sob MIT. Em `vendor/open-pencil/streaming`, index.ts e literals.ts são originais. Em projection.ts os imports da árvore, do catálogo e de appendAll foram direcionados ao adaptador local. O código do servidor Cloud não foi incluído. [Licença integral](licenses/OpenPencil-MIT.txt).
- O pacote de Design JSX inclui [avisos e licenças de Lezer, Acorn e entities](licenses/JSX-dependencies.txt). Preserve este arquivo e a pasta licenses ao redistribuir os pacotes.


O catálogo em `public/icons.js` contém ícones do pacote Lucide. Licença original:

```text
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, corner-up-left, corner-up-right, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

```


As fontes locais Inter, Newsreader, Manrope e JetBrains Mono são distribuídas sob SIL Open Font License. As licenças e seus avisos de autoria estão em `public/fonts/*-LICENSE.txt`.

O suporte a mascotes do Imhotep implementa o contrato JSON v1 e o modelo de volume por seções transversais do projeto open-bot-avatar. Licença original:

```text
MIT License

Copyright (c) 2026 Dominik Scholz

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

As variantes TTF de Inter, JetBrains Mono e Newsreader vêm de google/fonts (ofl/inter, ofl/jetbrainsmono e ofl/newsreader). Os arquivos Bold são instâncias estáticas do peso 700 geradas com FontTools para os renderizadores Rust. Newsreader.woff2 é a versão comprimida para a interface web.

## Importadores e sessões

- Copyright (c) 2026 Danila Poyarkov and OpenPencil contributors. [MIT](licenses/OpenPencil-MIT.txt). Usamos @open-pencil/fig, @open-pencil/kiwi, @open-pencil/std e @open-pencil/html-engine 0.19.0. O binário WASM é distribuído sem alterações. Consulte [avisos e fontes do WASM](licenses/OpenPencil-HTML-WASM.md), [Kiwi](licenses/Kiwi-NOTICE.txt) e [dependências de importação e colaboração](licenses/Import-Collab-dependencies.txt).
- Em vendor/open-pencil/harness, service.ts, protocol.ts, backends/types.ts e session-store.ts vêm da [mesma revisão MIT do OpenPencil](https://github.com/open-pencil/open-pencil/tree/adb01fe78c116e9e8b61d425e38c6bd8942c66ad/packages/harness/src). Adaptamos os identificadores de protocolo para Codex, Claude Code, OpenCode e read-only e substituímos a gravação atômica pelo módulo local atomic.ts. O adaptador em scripts/harness.ts é do Imhotep.
- A grade espacial é implementação própria em Rust inspirada no Desigma. A colaboração usa Yrs no binário e Yjs nos testes de interoperabilidade.

## OAuth da ponte MCP

A ponte usa [jose](https://github.com/panva/jose) para validar tokens JWT e consultar as chaves públicas do emissor. A distribuição inclui a [licença MIT e o aviso de copyright](licenses/jose-LICENSE.md).

## generate-icons

[generate-icons](https://github.com/sergiobanhos/generate-icons/tree/e407e6d28d8a6f4c4a81f31da6c7bc18380e7712) — Copyright (c) 2026 Sergio Banhos.
Skill, references, assets and helper scripts are distributed under the [MIT License](integrations/studio/skills/generate-icons/LICENSE).
