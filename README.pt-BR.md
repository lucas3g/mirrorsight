<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128.png" width="96" alt="Logo do Mirrorsight" />

# Mirrorsight

**Um overlay de price check rápido e bonito para Path of Exile 1 e 2.**
Passe o mouse sobre um item, aperte <kbd>Ctrl</kbd> + <kbd>D</kbd> e saiba quanto ele vale — sem sair do jogo.

![Rust](https://img.shields.io/badge/Rust-1.80+-000000?logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Svelte](https://img.shields.io/badge/Svelte-5-FF3E00?logo=svelte&logoColor=white)
![Plataforma](https://img.shields.io/badge/plataforma-Windows-0078D6?logo=windows&logoColor=white)
![Licença](https://img.shields.io/badge/licen%C3%A7a-MIT-green)
[![Download](https://img.shields.io/github/v/release/lucas3g/mirrorsight?label=download&logo=github&color=2ea44f)](https://github.com/lucas3g/mirrorsight/releases/latest)

[English](README.md) · **Português** · [中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md)

<img src="docs/screenshots/pt-BR/price-check.png" alt="Painel de price check do Mirrorsight" width="100%" />

</div>

---

## ✨ O que é o Mirrorsight?

O Mirrorsight é um overlay leve que fica por cima do Path of Exile. Quando você aperta a hotkey sobre
um item, ele lê o item, pesquisa no **trade oficial** com filtros sensatos e mostra — ao lado do
cursor — o **preço estimado**, a **distribuição de preços**, os **filtros por mod editáveis** e as
**listagens ao vivo**. Quando terminar, <kbd>Esc</kbd> fecha o painel e devolve o foco ao jogo.

É escrito em **Rust** (rápido, pouca memória, sem Electron) com interface em **Svelte 5** sobre o **Tauri 2**.

## 🚀 Funcionalidades

| | |
|---|---|
| 🎯 **Price check com uma tecla** | <kbd>Ctrl</kbd>+<kbd>D</kbd> sobre qualquer item abre o painel ao lado do cursor. |
| 📋 **Ctrl+C também funciona** | Com *Ctrl+C abre o price check* ligado (padrão), o atalho de copiar do próprio jogo lê o item com os tiers e abre o overlay — o texto continua sendo copiado. |
| 🧮 **Estimativa inteligente** | Mínimo, mediana e máximo, mais um indicador de confiança baseado na quantidade de anúncios. |
| 💡 **Preço sugerido** | Percentis *Compra* (p25), *Justo* (p50) e *Venda* (p75), com a nota `~b/o` pronta para copiar. |
| 🎛️ **Filtros por mod editáveis** | Liga/desliga mods, vê o tier (T1…T*n*) e o range do roll, ajusta mín/máx, usa a margem e adiciona mods por busca de texto (pseudo incluídos). |
| 💾 **Presets** | Salve suas combinações de filtros favoritas por jogo e reutilize. |
| 📊 **Gráfico de distribuição** | Histograma dos preços com marcadores p25 / p50 / p75. |
| 💰 **Currency em bulk** | Currency e itens empilháveis são precificados pela troca em massa (preço por unidade, estoque, vendedor). |
| ⚡ **Quick price** | Preço instantâneo do **poe.ninja** com tendência de 7 dias — sem busca no trade. |
| 🧠 **Avaliação de itens** | Cada anúncio recebe duas avaliações independentes: **upgrade** para a sua build (Melhor / Pior / Equivalente, comparando o conjunto de stats, o cap de resistências e os requisitos de atributo do seu build do Path of Building) e **qualidade do item** (0–100 por tiers, rolls e potencial de crafting; únicos pelas faixas reais de roll). Mods sem dados suficientes aparecem como *inconclusivos*, nunca como roll perfeito. Os anúncios ficam agrupados em Melhor / Equivalente / Pior, e o ícone de olho mostra exatamente quais stats mudam. |
| 🕘 **Histórico** | Todo price check fica salvo e pode ser reaberto com os mesmos filtros. |
| ⌨️ **Paleta de comandos** | <kbd>Ctrl</kbd>+<kbd>K</kbd> para ir a qualquer lugar, trocar jogo ou liga, limpar histórico… |
| 🎮 **PoE 1 e PoE 2** | Troque de jogo e de liga pela barra de título. |
| 🌐 **7 idiomas** | English, Português, Español, Deutsch, 简体中文, 日本語 e 한국어 — por padrão segue o idioma do sistema. |
| 🛡️ **Respeita o rate limit** | Segue os headers `X-Rate-Limit-*` da API oficial — sem ban, sem spam. |

## 🔍 Como funciona

```mermaid
flowchart LR
    A[🎮 Mouse sobre o item<br/>Ctrl + D] --> B[📋 Copia o texto do item<br/>cópia avançada com tiers]
    B --> C[🧩 Parser<br/>texto → Item tipado]
    C --> D{Tipo do item}
    D -->|Equipamento, gems, mapas…| E[🔎 API oficial do trade<br/>busca + listagens]
    D -->|Currency / empilháveis| F[💱 Troca em bulk]
    D -->|Quick price| G[📈 poe.ninja]
    E --> H[🧮 Estatísticas<br/>mín · mediana · máx · p25/p50/p75]
    F --> H
    G --> I
    H --> I[🪟 Painel overlay<br/>ao lado do cursor]
```

1. **Captura** – com a janela do jogo em foco, a hotkey dispara o atalho de "copiar item" do próprio
   jogo e lê o texto do clipboard (o conteúdo anterior do clipboard pode ser restaurado automaticamente).
2. **Parse** – o texto vira um item tipado: raridade, base, item level, qualidade, sockets, influências
   e cada modificador casado com a lista de stats da trade API (com tier e range do roll).
3. **Busca** – o Mirrorsight monta a query do trade com os mods que importam (pré-marcados conforme
   suas configurações), respeitando os limites da API.
4. **Análise** – as listagens são convertidas para uma moeda comum (usando a cotação do divine no
   poe.ninja) e resumidas: mín / mediana / máx, percentis, confiança.
5. **Exibição** – o overlay abre ao lado do cursor. Mude qualquer filtro e a busca roda de novo
   sozinha. <kbd>Esc</kbd> fecha e devolve o foco ao jogo.

## 📸 Prints

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/pt-BR/price-check.png" alt="Price check" /><br/><sub><b>Price check</b> — estimativa, preço sugerido, filtros e listagens agrupadas pelo veredito de upgrade</sub></td>
    <td width="50%"><img src="docs/screenshots/pt-BR/evaluation.png" alt="Avaliação do item" /><br/><sub><b>Avaliação do item</b> — o que muda para a sua build e a qualidade do item (ícone de olho)</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/pt-BR/distribution.png" alt="Distribuição" /><br/><sub><b>Distribuição</b> — histograma com marcadores de percentil</sub></td>
    <td><img src="docs/screenshots/pt-BR/bulk-currency.png" alt="Currency em bulk" /><br/><sub><b>Currency em bulk</b> — ofertas da troca com estoque</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/pt-BR/quick-price.png" alt="Quick price" /><br/><sub><b>Quick price</b> — valor do poe.ninja e tendência de 7 dias</sub></td>
    <td><img src="docs/screenshots/pt-BR/history.png" alt="Histórico" /><br/><sub><b>Histórico</b> — os últimos 50 price checks, reabra com os mesmos filtros</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/pt-BR/command-palette.png" alt="Paleta de comandos" /><br/><sub><b>Paleta de comandos</b> — <kbd>Ctrl</kbd>+<kbd>K</kbd></sub></td>
    <td><img src="docs/screenshots/pt-BR/settings-hotkeys.png" alt="Hotkeys" /><br/><sub><b>Hotkeys</b> — atalhos remapeáveis</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/pt-BR/settings-general.png" alt="Configurações" /><br/><sub><b>Configurações</b> — idioma da interface, jogo, liga, atualização automática</sub></td>
    <td><img src="docs/screenshots/pt-BR/settings-price-check.png" alt="Build do Path of Building" /><br/><sub><b>Build do Path of Building</b> — item set e skill set para o veredito de upgrade</sub></td>
  </tr>
</table>

> A interface está disponível em English, Português, Español, Deutsch, 简体中文, 日本語 e 한국어 (**Configurações → Geral → Idioma da interface**; por padrão segue o idioma do sistema). Os prints foram tirados no modo demonstração embutido.

## 📦 Como usar

1. **Instale** — baixe o `Mirrorsight_x.y.z_x64-setup.exe` da [última release](https://github.com/lucas3g/mirrorsight/releases/latest) e execute
   (ou gere você mesmo, veja [Desenvolver](#-desenvolver)). O app fica na bandeja do sistema.
2. **Configure** — em **Configurações → Geral**, escolha o jogo (PoE 1 / PoE 2) e a liga.
3. **Jogue** — no jogo, passe o mouse sobre um item e aperte <kbd>Ctrl</kbd>+<kbd>D</kbd>. <kbd>Esc</kbd> fecha.

Sem o jogo aberto? Cole o texto de um item na janela principal com <kbd>Ctrl</kbd>+<kbd>V</kbd>
(ou <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd> para quick price).

### ⌨️ Hotkeys padrão

| Hotkey | Ação |
|---|---|
| <kbd>Ctrl</kbd> + <kbd>D</kbd> | Price check do item sob o cursor |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>D</kbd> | Price check já fixado na tela |
| <kbd>Ctrl</kbd> + <kbd>C</kbd> | Price check com tiers; o texto continua sendo copiado (dá para desligar em **Configurações → Geral**) |
| <kbd>Shift</kbd> + <kbd>Space</kbd> | Mostrar / ocultar o overlay |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>O</kbd> | Abrir configurações |
| <kbd>Ctrl</kbd> + <kbd>K</kbd> | Paleta de comandos (dentro do Mirrorsight) |
| <kbd>Esc</kbd> | Fecha o painel e devolve o foco ao jogo |

Todas as hotkeys globais podem ser remapeadas em **Configurações → Hotkeys**. Elas só ficam
registradas enquanto a janela do jogo está em foco, então nunca roubam teclas de outros apps.

> **Dica:** se o Path of Exile roda como administrador, rode o Mirrorsight como administrador
> também — o Windows bloqueia o envio de teclas de um processo comum para um elevado.

### ⚙️ Configurações

- **Geral** — idioma da interface, jogo, liga, idioma do cliente, moeda de exibição, restaurar clipboard, Ctrl+C abre o price check, iniciar com o Windows, atualizar automaticamente.
- **Price check** — range dos mods, mostrar vendedores offline, filtros marcados por padrão, nível padrão do preço sugerido, build do Path of Building (com item set e skill set) para o veredito de upgrade, histórico, presets.
- **Aparência** — escala da interface (90–130 %), densidade, reduzir animações.

### 🔁 Atualizações automáticas

A partir da v0.4.0 o Mirrorsight se atualiza sozinho pelas Releases do GitHub. Ao abrir o app, uma versão nova é instalada na hora (uma barrinha de progresso e ele reabre). Se sair uma versão enquanto você joga, ela é baixada em segundo plano e aparece o botão **Reiniciar para atualizar** na barra de status e no menu da bandeja — nada fecha sem o seu clique. Dá para desligar em **Configurações → Geral**. Quem está na 0.3.0 ou anterior precisa instalar uma vez manualmente.

## 🛠 Desenvolver

Requisitos: **Rust ≥ 1.80**, **Node ≥ 20**, Windows 10/11 (WebView2).

```sh
cd apps/desktop
npm install
npm run dev          # só a UI, no navegador, com dados de demonstração
npx tauri dev        # o app completo
npx tauri build      # instalador NSIS em <raiz>/target/release/bundle/nsis
```

Testes e lint:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cd apps/desktop && npm run check
# contra as APIs reais (consome rate limit — rode com moderação):
cargo test -p mirrorsight-infrastructure --test live -- --ignored --nocapture
```

Prints dos READMEs: `node tools/screenshots/capture.mjs` compila o demo e captura todos os idiomas em `docs/screenshots/<idioma>/` (Node ≥ 22 e Edge ou Chrome; `--locales en,pt-BR` limita os idiomas).

### 🧱 Arquitetura (clean architecture)

```
crates/domain          entidades, regras puras e ports (traits). Sem I/O.
crates/parser          texto do Ctrl+C / Ctrl+Alt+C → Item (mods casados com stats da trade API)
crates/application     casos de uso (price check, copiar item do jogo, configurações, ligas)
crates/infrastructure  adapters: trade API + rate limiter, poe.ninja, Win32, clipboard, settings, builds do PoB
crates/gamedata        base de conhecimento de cada jogo embutida (únicos, tiers, bases, gemas) + regras da avaliação
apps/desktop/src-tauri composition root, comandos, hotkeys, overlay, bandeja
apps/desktop/src       UI Svelte 5; fala com o backend só pela porta `Backend`
                       (adapters: Tauri real e demo para o navegador)
```

### 🔄 Manutenção a cada liga

- **Stats da trade API** (o parser depende deles para reconhecer mods):
  `node tools/stats/update-stats.mjs` → atualiza `crates/parser/data/stats-*.tsv`.
- **Base de conhecimento de itens** (faixas e variantes de únicos, tiers de mods, bases, tags de gemas) a partir
  da última release do Path of Building: `node tools/gamedata/update-gamedata.mjs` → atualiza
  `crates/gamedata/data/*.json` (`--game poe1 --local "<pasta do PoB>"` lê uma instalação local). Pesos, sinergias e
  limiares ficam em `crates/gamedata/data/rules-<poe1|poe2>.json`, editado à mão. Depois rode `cargo test`.
- **Ícones de currency**: extraídos da instalação local do jogo para
  `apps/desktop/public/assets/currency/` (PNG + `manifest.json`).

## ⚠️ Aviso

Projeto independente, **não afiliado nem endossado pela Grinding Gear Games**. Arte de itens e
currency © Grinding Gear Games. Usa as APIs públicas de pathofexile.com respeitando os limites
informados nos headers `X-Rate-Limit-*`. Não lê a memória do jogo nem automatiza gameplay — usa apenas
o atalho de copiar item do próprio jogo.

## 📄 Licença

[MIT](LICENSE)
