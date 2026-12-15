# Materialfast — Auditoria visual (Etapa 2)

Baseado em `~/materialfast-drafts/reference/DESCRIPTIONS.md` (seções 7, 8, 11–16)
cruzado com o código atual em `src/ui.rs`, `src/theme.rs` e `src/expressive.rs`.
Nenhuma imagem foi reaberta; os hex do documento são aproximações não confirmadas
(seção 0 do documento). Os contrastes abaixo foram calculados sobre os tokens
reais da paleta `ORIGINAL` e das paletas Matugen geradas em `theme.rs`.

## Veredito sobre H1–H6

| Hipótese | Documento | Código atual | Veredito |
|---|---|---|---|
| H1 `Library`/descrição da sidebar | `#5B5A63/#0E0E13` ≈ 2,83:1 | `Library` usa `theme::faint()` (ui.rs:6159), 122 alpha sobre base ≈ **1,91:1** | **Confirmada e pior** no token atual |
| H2 `NOW PLAYING` | `#7B7A82/#0E0E13` ≈ 4,54:1 | eyebrow/muted ≈ 3,9:1 sobre base | Provável, depende da superfície (D6) |
| H3 subtítulos desabilitados | `#38383D/#1D1D22` ≈ 1,44:1 | hoje há `disabled_title_on` (≥3:1) e `dimmed_on` (≥2,3:1) em theme.rs | **Substancialmente corrigido** no sistema de settings |
| H4 `NOW PLAYING` no Settings | 1,50:1 com fundo variável | idem H2 | Pendente (D6) |
| H5 `Filter queue`/placeholder | ≈ 1,11:1 | placeholders usam `theme::faint()` (ui.rs:7534 etc.) ≈ 1,9:1 | Confirmada parcialmente |
| H6 hierarquia título ativo×atenuado | julgamento de design | `setting_galleys` + `RowState` já diferenciam; descrições via `description_on` (≥4,5:1) | Melhorou; descrições OK, placeholders/eyebrows são o resíduo |

## Achados acionáveis (Etapas 3–4, com aprovação)

1. **Placeholders e eyebrows com `faint()`** (~20 usos de texto em ui.rs:
   hints de busca/filtros, `Library`, tempos do player, fonte das letras).
   O token rende ~1,9:1 sobre a base — abaixo dos 3:1 que o próprio
   `theme.rs` exige para ícones (`ICON_CONTRAST`) e títulos desabilitados.
   Correção barata e consistente: usar `description_on(surface)` (já garante
   ≥4,5:1) ou `disabled_title_on(surface)` (≥3:1) conforme o papel, em vez de
   `faint()` cru. **Não** clarear o token `faint` globalmente — ele também é
   usado para ícones decorativos e divisores.
2. **Descrições de settings já estão corretas**: `description_on` garante
   4,5:1 e há testes em theme.rs (linhas ~1298–1336). Não mexer.
3. **Formas expressivas já existem** além do relatado: `expressive.rs` tem
   10 formas de capa (Cookie9/scallop, Burst, Flower, Sunny, Puffy…) via
   `cover_shape`, e `ui.rs` tem `wave_strip`. A direção da seção 13
   (scallop pontual, wavy como acento) já está parcialmente implementada —
   evolução é curadoria de uso, não criação do zero.
4. **Acento**: `ORIGINAL` já é saturado (`#F4623F`) e as paletas Matugen são
   dinâmicas. Nada a importar do Swiftify (seção 13.4/14.1).
5. **Pendências D5–D8** (medidas de casca, superfície do `NOW PLAYING`,
   fronteira toolbar×fila) não têm resposta no código — são medidas de
   print. Ficam pendentes até você validar visualmente.
6. **Settings**: a seção nova de tradução foi alinhada aos padrões existentes
   (`toggle_row`/escala, `setting_icon_color`, raio `RADIUS_MD`, nota de rodapé
   como em hotkeys). Toggle duplicado de tradução foi removido de Settings —
   o controle canônico é o do painel de letras, como no upstream.

## O que NÃO fazer (seções 13.4/14/16.4)

- Não importar paleta lilás/teal fixa nem cromo macOS.
- Não substituir Matugen/tema dinâmico.
- Não remover funcionalidades para "ficar igual" a outra referência.
- Não declarar validação visual sem rodar o app.
