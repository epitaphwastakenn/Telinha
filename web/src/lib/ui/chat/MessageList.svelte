<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { app } from '../../state.svelte';
  import { rgb, rgba, ts, withAlpha } from '../../theme';
  import { RECENT } from '../../chatExtras.svelte';
  import { dateLine } from '../../chat/dates';
  import { dragTarget, lastAtOrAbove, pageTarget, scrollMax, thumbOf, type ScrollMetrics } from '../../chat/layout';
  import { newBelowCount } from '../../chat/rows';
  import JumpBar from './JumpBar.svelte';
  import ListSkeleton from './ListSkeleton.svelte';
  import ListStart from './ListStart.svelte';
  import MessageRow from './MessageRow.svelte';
  import PendingRow from './PendingRow.svelte';
  import { chatScope } from './scope.svelte';

  const scope = chatScope();
  const p = $derived(scope.palette);
  const room = $derived(scope.room);
  const chat = $derived(scope.chat);
  const me = $derived(scope.me);
  const rows = $derived(scope.rows);
  const byId = $derived(scope.byId);
  const dividerId = $derived(scope.dividerId);

  let scroller = $state<HTMLDivElement>();
  let content = $state<HTMLDivElement>();
  let metrics = $state<ScrollMetrics>({ top: 0, height: 0, view: 0 });
  let scrollFrame = 0;

  function measure() {
    if (!scroller) return;
    const top = scroller.scrollTop;
    const height = scroller.scrollHeight;
    const view = scroller.clientHeight;
    if (metrics.top !== top || metrics.height !== height || metrics.view !== view) metrics = { top, height, view };
  }

  function onScroll() {
    if (!scroller) return;
    const max = scroller.scrollHeight - scroller.clientHeight;
    const stick = scroller.scrollTop >= max - 1;
    if (app.chat.stick !== stick) app.chat.stick = stick;
    if (scrollFrame) return;
    scrollFrame = requestAnimationFrame(() => {
      scrollFrame = 0;
      if (!scroller) return;
      measure();
      if (scroller.scrollTop < 500 && !app.chat.stick) loadOlder();
      showDatePill();
    });
  }

  $effect(() => () => cancelAnimationFrame(scrollFrame));

  let datePill = $state<string | null>(null);
  let dateTimer: ReturnType<typeof setTimeout> | null = null;

  function topRow(): HTMLElement | null {
    if (!scroller || !content) return null;
    const list = content.querySelectorAll<HTMLElement>('[data-msg]');
    const found = lastAtOrAbove(list.length, (index) => list[index].offsetTop, scroller.scrollTop + 12);
    return found >= 0 ? list[found] : null;
  }

  function showDatePill() {
    if (!scroller) return;
    if (app.chat.stick) {
      datePill = null;
      return;
    }
    const row = topRow();
    const message = row?.dataset.msg ? byId.get(row.dataset.msg) : undefined;
    if (!message) return;
    datePill = dateLine(new Date(message.created_at));
    if (dateTimer) clearTimeout(dateTimer);
    dateTimer = setTimeout(() => (datePill = null), 1200);
  }

  function loadOlder() {
    if (!scroller || !chat?.hasMore || chat.loading) return;
    const fromEnd = scroller.scrollHeight - scroller.scrollTop;
    void app.chat.load(room, true).then(() => tick()).then(() => {
      if (!scroller) return;
      scroller.scrollTop = scroller.scrollHeight - fromEnd;
      measure();
    });
  }

  export function toPresent() {
    app.chat.divider = null;
    app.chat.stick = true;
    if (scroller) scroller.scrollTop = scroller.scrollHeight;
  }

  function onWheel(e: WheelEvent) {
    if (e.deltaY < 0) app.chat.stick = false;
  }

  // Follow new messages while at the bottom.
  $effect(() => {
    void rows.length;
    void chat?.pending.length;
    void room;
    if (app.chat.stick) {
      void tick().then(() => {
        if (scroller && app.chat.stick) scroller.scrollTop = scroller.scrollHeight;
        measure();
      });
    } else void tick().then(measure);
  });

  $effect(() => {
    if (!scroller) return;
    const observer = new ResizeObserver(() => {
      if (app.chat.stick && scroller) scroller.scrollTop = scroller.scrollHeight;
      measure();
    });
    observer.observe(scroller);
    if (content) observer.observe(content);
    return () => observer.disconnect();
  });

  const max = $derived(scrollMax(metrics));
  const thumb = $derived(thumbOf(metrics, max));
  let dragging = $state<{ y: number; from: number } | null>(null);

  function trackDown(e: PointerEvent) {
    if (!scroller || !thumb) return;
    const rect = scroller.getBoundingClientRect();
    const target = pageTarget(e.clientY - rect.top, thumb.top, metrics);
    scroller.scrollTop = Math.min(Math.max(target, 0), max);
    app.chat.stick = target >= max - 1;
  }

  function thumbDown(e: PointerEvent) {
    e.stopPropagation();
    dragging = { y: e.clientY, from: metrics.top };
    app.chat.stick = false;
    const move = (ev: PointerEvent) => {
      if (!dragging || !scroller || !thumb) return;
      const target = dragTarget(dragging.from, ev.clientY - dragging.y, max, metrics.view, thumb.size);
      scroller.scrollTop = target;
      app.chat.stick = target >= max - 1;
    };
    const up = () => {
      dragging = null;
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', up);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', up);
  }

  const away = $derived(!app.chat.stick && max - metrics.top > 600);
  let leftAt = $state<number | null>(null);

  $effect(() => {
    if (app.chat.stick) leftAt = null;
    else if (leftAt == null) leftAt = untrack(() => chat?.messages[chat.messages.length - 1]?.created_at ?? 0);
  });

  const newBelow = $derived(leftAt == null || !chat ? 0 : newBelowCount(chat.messages, leftAt, me));

  let freshFrom = $state(0);

  $effect(() => {
    if (freshFrom === 0 && chat?.loaded) freshFrom = untrack(() => chat?.messages[chat.messages.length - 1]?.created_at ?? 1);
  });

  let dividerShown: string | null = null;

  $effect(() => {
    const id = dividerId;
    if (!id || !scroller || id === dividerShown) return;
    dividerShown = id;
    void tick().then(() => {
      const row = scroller?.querySelector<HTMLElement>(`[data-msg="${CSS.escape(id)}"]`);
      if (!scroller || !row) return;
      const top = row.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      if (scroller.scrollHeight - top <= scroller.clientHeight - 40) return;
      app.chat.stick = false;
      scroller.scrollTop = Math.max(top - 64, 0);
      measure();
    });
  });

  // A reply's original brought into view: the minimal scroll that shows it whole (GPUI's
  // `scroll_to_item`), once its row is drawn. It glows meanwhile (`flashGlow`).
  $effect(() => {
    const id = app.chat.scrollTo;
    void rows.length;
    if (!id || !scroller) return;
    if (!byId.has(id)) {
      app.chat.scrollTo = null;
      return;
    }
    void tick().then(() => {
      if (!scroller || app.chat.scrollTo !== id) return;
      const row = scroller.querySelector(`[data-msg="${CSS.escape(id)}"]`);
      if (!row) return;
      app.chat.scrollTo = null;
      const view = scroller.getBoundingClientRect();
      const box = row.getBoundingClientRect();
      if (box.top < view.top) scroller.scrollTop += box.top - view.top;
      else if (box.bottom > view.bottom) scroller.scrollTop += box.bottom - view.bottom;
      app.chat.stick = false;
      measure();
    });
  });
</script>

<div class="rel grow col">
  <div class="list" bind:this={scroller} onscroll={onScroll} onwheel={onWheel}>
    <div class="content" bind:this={content}>
      {#if !chat?.loaded}
        <ListSkeleton />
      {:else}
        <ListStart {chat} />
        {#each rows as row, i (row.message.id)}
          {#if row.day}
            <div style="margin:16px 16px 4px;display:flex;align-items:center;gap:8px">
              <div class="grow" style="height:1px;background:{rgba(p.glass_border)}"></div>
              <div style="font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">{row.look.date}</div>
              <div class="grow" style="height:1px;background:{rgba(p.glass_border)}"></div>
            </div>
          {/if}
          {#if row.message.id === dividerId}
            <div class="new-line" style="--danger:{rgb(p.danger)};font-size:{ts(10.5)}px">
              <div class="grow" style="height:1px;background:{rgb(p.danger)}"></div>
              <div class="new-tag">Novas</div>
            </div>
          {/if}
          <MessageRow {row} hovered={scope.hoverFlags[row.message.id] === true} recent={i >= rows.length - RECENT} {freshFrom} />
        {/each}
        {#each chat.pending as pending, i (pending.nonce)}
          <PendingRow {pending} head={i === 0 && (rows.length === 0 || rows[rows.length - 1].message.author_id !== me)} />
        {/each}
        <div class="noshrink" style="height:18px"></div>
      {/if}
    </div>
  </div>
  {#if datePill}
    <div class="date-pill" style="background:{withAlpha(p.panel, 0.92)};border:1px solid {rgba(p.glass_border)};font-size:{ts(11)}px;color:{rgb(p.text)}">{datePill}</div>
  {/if}
  {#if thumb}
    <div class="scrollbar" role="presentation" onpointerdown={trackDown}>
      <div
        class="thumb"
        role="presentation"
        onpointerdown={thumbDown}
        style="top:{thumb.top}px;height:{thumb.size}px;background:{withAlpha(p.text, dragging ? 0.42 : 0.18)};--hover:{withAlpha(p.text, 0.32)}"
      ></div>
    </div>
  {/if}
</div>
{#if away || newBelow > 0}
  <JumpBar {newBelow} {toPresent} />
{/if}

<style>
  .list {
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: none;
  }
  .list::-webkit-scrollbar {
    display: none;
  }
  .content {
    position: relative;
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
  }
  .date-pill {
    position: absolute;
    top: 8px;
    left: 50%;
    translate: -50% 0;
    z-index: 4;
    height: 24px;
    padding: 0 10px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    font-weight: 600;
    white-space: nowrap;
    pointer-events: none;
  }
  .new-line {
    margin: 10px 16px 0;
    display: flex;
    align-items: center;
    color: var(--danger);
  }
  .new-tag {
    padding: 0 6px;
    height: 16px;
    display: flex;
    align-items: center;
    border-radius: 0 4px 4px 0;
    background: var(--danger);
    color: #ffffff;
    font-weight: 600;
  }
  .scrollbar {
    position: absolute;
    top: 0;
    bottom: 0;
    right: 3px;
    width: 10px;
  }
  .thumb {
    position: absolute;
    left: 2px;
    right: 2px;
    border-radius: 9999px;
  }
  .scrollbar:hover .thumb {
    background: var(--hover) !important;
  }
</style>
