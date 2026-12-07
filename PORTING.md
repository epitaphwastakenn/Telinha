# Porting the GPUI app to Svelte 5 (Tauri 2)

Goal: **pixel-identical** UI and behavior. `crates/app` (GPUI, Rust) is the reference and is never
edited. The port lives in `web/` (Svelte 5 + TS) and `crates/desktop/` (Tauri 2 backend).

## Layout of the port

- `web/src/lib/state.svelte.ts` — `App` class (`app` singleton): the port of `SealScreenApp`
  (fields as `$state`, methods with the same names in camelCase). Owned by the lead; **sub-ports
  must not edit it**. Put new state in your own module (see below).
- `web/src/lib/theme.ts` — palette (`app.palette`: `base, panel, elevated, text, muted, accent,
  border, selected, green, purple, blue, danger, glass_*` as numbers), `rgb(n)`, `rgba(n)` (for
  `glass_*` 0xRRGGBBAA values), `withAlpha(n, a)`, `mix`, `readableName`, `ts()` (text size),
  `rad()` (corner radius), `dn()` (density), `FONT=13, FONT_SM=12, FONT_MD=14, BTN_H=36, INPUT_H=38`,
  `railBg/channelBg/contentBg(p)`, `railSolid/channelSolid/contentSolid(p)`, `hover(p)`,
  `active(p)`, `hoverBorder(p)`.
- `web/src/lib/style.ts` — `boxShadow`, `glow`, `elevation`, `glowCss(color, alpha, blur)`,
  `elevationCss(strength)`, `gradient(angle, c0, s0, c1, s1, w?, h?)` (GPUI's gradient geometry —
  pass the box size for non-axis angles), `gradientRgb`, `groupColor`, `glyphInitials`.
- `web/src/lib/anim.svelte.ts` — `approach`, `spring`, `easeOutCubic`, `easeOutBack`,
  `easeOutOvershoot`, `smoothstep`, `pulseValue`, `clock` (`clock.t` seconds, ~30 fps while a
  component calls `useClock()`), `onFrame(step)`, `animating()`, `artTime`, `STILL`.
- `web/src/lib/ui/*.svelte` — components. Existing widgets: `Icon` (Segoe Fluent glyph,
  `icons.*`), `LineIcon` (Lucide, `line.*`), `Avatar`, `DecoratedAvatar`, `StatusAvatar`,
  `Nameplate`, `Badge`, `Btn` (tones `primary|secondary|ghost|danger`, props `glyph text style tip
  onclick on` + children), `LiveBadge`, `LoadingDots`, `ResizeHandle`, `Tooltip`.
- `web/src/lib/tooltip.svelte.ts` — `use:tip={'text'}` or `use:tip={{ text, keys }}` (GPUI's
  `.tooltip(tip(...))` / `tip_keys`).
- `web/src/lib/api.ts` — `invoke(cmd, args)`; commands are in `crates/desktop/src/api.rs`
  (`api_*`, one per `sealscreen_cloud::Api` method) and `commands.rs`. Media URLs: `avatarUrl`,
  `bannerUrl`, `iconUrl`, `media(path)`.
- `web/src/lib/types.ts` — the Worker's data types.
- `web/src/lib/fonts.ts` — `nameStyle(font, size)` (= `styled_name`), `appFont`.

## GPUI → CSS rules

- 1 GPUI px = 1 CSS px. GPUI rem = 16px: `px_1`=4, `px_2`=8, `px_3`=12, `px_4`=16, `px_5`=20,
  `gap_1`=4, `gap_2`=8, `gap_3`=12, `p_2`=8, `mt_2`=8, `mb_2`=8, `py_1`=4, `pt_4`=16, `mt_5`=20...
- `div()` is `display:block`; `.flex()` → `display:flex` (row); `.flex_col()` → column;
  `.items_center()`, `.justify_center()`, `.justify_between()`, `.flex_1()` → `flex:1 1 0%`,
  `.flex_shrink_0()`, `.min_w(px(0.))`, `.size_full()`, `.absolute()`, `.relative()`,
  `.inset_0()`, `.overflow_hidden()`, `.overflow_y_scroll()` → `overflow-y:auto` with the
  `.scroll-y` class (no visible scrollbar), `.rounded_full()` → `border-radius:9999px`.
- Text: default `line-height` is 1.618 (set on body; never override unless the Rust sets
  `.line_height`). `.text_size(ts(x))` → `font-size:{ts(x)}px`. `.truncate()` → class `truncate`.
  Font weights: MEDIUM 500, SEMIBOLD 600, BOLD 700. `.italic()` → `font-style:italic`.
  `.text_center()` → `text-align:center`. `.underline()` → `text-decoration:underline`.
- `.rounded(rad(x))` → `border-radius:{rad(x)}px` — always keep `rad()`/`ts()`/`dn()` exactly as
  the Rust uses them; plain `px(x)` stays a plain number.
- `.border_1()` + `.border_color(c)` → `border:1px solid c`; `.border_b_1()` → `border-bottom`.
  Borders are inside the box (`box-sizing: border-box` is global).
- `.shadow(glow(c, a, b))` → `box-shadow:{glowCss(c,a,b)}`; `.shadow(elevation(s))` →
  `box-shadow:{elevationCss(s)}` (never write raw box-shadows: GPUI blur = CSS blur / 2).
- `gpui::linear_gradient(angle, stop(c0, s0), stop(c1, s1))` → `gradient(angle, c0, s0, c1, s1, w, h)`
  (for 90/180/0/270 the size is not needed).
- `.opacity(x)` → `opacity:x`. `.hover(|s| ...)` → a CSS `:hover` rule, usually through CSS
  variables set inline (`--hover:{hover(p)}` + `.x:hover{background:var(--hover)}`); hover changes
  in GPUI are instant (no transitions) except `Btn`. `.group("g")` + `.group_hover("g", ...)` →
  `.parent:hover .child { ... }`. `.active(|s| ...)` → `:active`.
- `.cursor_pointer()` → `cursor:pointer` (class `pointer`).
- `.id(...)` is not needed. `.occlude()` on overlays = the element captures pointer events.
- Colors: `rgb(p.x)`, `gpui::rgba(p.glass_*)` → `rgba(p.glass_x)`, `with_alpha(c, a)` → `withAlpha(c, a)`.
- `gpui::deferred(view).with_priority(n)` = an overlay drawn above the rest: render it in the
  overlay layer with `z-index: n`.
- Animations: GPUI animates fields with `approach(&mut x, target, rate, dt, motion)` each frame.
  Port the field as `$state` in your module and step it in an `onFrame((dt) => ...)` callback
  with the same rate (`approach` returns the new value). Use the same easing functions on it.
- Inputs: GPUI's text fields are custom; use native `<input>`/`<textarea>` styled to look the same
  (transparent background, no outline, `caret-color: accent`, same font size / line height,
  placeholder color `muted`).

## Sub-ports

Each sub-port owns new files only:
- state: `web/src/lib/<area>.svelte.ts` exporting a class instance with `$state` fields and
  functions taking `app` (import `{ app }` from `./state.svelte`). Read `app` freely; mutate
  `app` fields only where the Rust mutates the same `SealScreenApp` fields.
- views: `web/src/lib/ui/<Area>*.svelte`.
- Rust commands missing from `crates/desktop` are listed in your report (don't edit Rust).
Translate every view function line by line: same structure, sizes, colors, conditions, texts
(Portuguese), tooltips and click behavior. Keep the Rust doc comments as short comments.
