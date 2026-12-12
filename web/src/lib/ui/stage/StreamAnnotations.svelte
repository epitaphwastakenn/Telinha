<!-- Interactive stage annotations (Ping, Laser Pointer & Seamless Cursor-Centered Zoom)
     rendered over a stream's video surface in exact alignment with its `object-fit: contain`
     bounds.
     - Scroll wheel: seamlessly zooms in/out anchored at the exact video point under the mouse cursor.
     - Drag while zoomed in (when laser mode is off), or middle-click drag: pans around the zoomed stream.
     - Single click on video: pings that point for everyone watching AND shows a topmost
       click-through sonar ping on the screensharer's physical monitor (strictly 1 active
       ping at a time).
     - Hold & drag (or move while laser mode is toggled on): shines a live glowing laser
       pointer with a smooth comet trail and user badge. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { clock as frameClock } from '../../anim.svelte';
  import { app } from '../../state.svelte';
  import {
    annotationScaleOf,
    laserTrailConfigOf,
    pingDurationMsOf,
    stage,
    stageLaserTtlMs,
    strokeFadeMs,
    strokeLifetimeMs,
    type Frame,
    type StageLaser,
    type StagePing,
    type StageStroke,
  } from '../../stage.svelte';
  import { FONT_SM, rad, rgb, ts, withAlpha } from '../../theme';
  import Avatar from '../Avatar.svelte';

  let {
    streamId,
    frame,
    aspect = 16 / 9,
    interactive = false,
    overridePings = undefined,
    overrideLasers = undefined,
    overrideDrawings = undefined,
  }: {
    streamId: string;
    frame: Frame | null;
    aspect?: number;
    interactive?: boolean;
    overridePings?: StagePing[];
    overrideLasers?: StageLaser[];
    overrideDrawings?: StageStroke[];
  } = $props();

  let boxEl: HTMLDivElement | null = $state(null);
  let boxW = $state(0);
  let boxH = $state(0);

  onMount(() => {
    if (!boxEl) return;
    const update = () => {
      if (!boxEl) return;
      boxW = boxEl.clientWidth;
      boxH = boxEl.clientHeight;
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(boxEl);
    return () => ro.disconnect();
  });

  /** Exact video aspect ratio from the decoded ImageBitmap when available, else fallback. */
  const videoAspect = $derived.by(() => {
    if (frame instanceof ImageBitmap && frame.width > 0 && frame.height > 0) {
      return frame.width / frame.height;
    }
    const dims = stage.video.dims[streamId];
    if (frame instanceof MediaStream && dims && dims.w > 0 && dims.h > 0) return dims.w / dims.h;
    return aspect > 0 ? aspect : 16 / 9;
  });

  /** Fitted `object-fit: contain` rectangle inside `boxEl`. */
  const fit = $derived.by(() => {
    if (boxW <= 0 || boxH <= 0) return { x: 0, y: 0, w: 0, h: 0 };
    const containerAspect = boxW / boxH;
    if (containerAspect > videoAspect) {
      const h = boxH;
      const w = h * videoAspect;
      return { x: (boxW - w) * 0.5, y: 0, w, h };
    } else {
      const w = boxW;
      const h = w / videoAspect;
      return { x: 0, y: (boxH - h) * 0.5, w, h };
    }
  });

  const annotScale = $derived(annotationScaleOf(app.settings.annotation_size));
  const laserTrailMs = $derived(laserTrailConfigOf(app.settings.laser_trail_length).durationMs);
  const pingDurationMs = $derived(pingDurationMsOf(app.settings.ping_duration));
  const showLabels = $derived(app.settings.show_annotation_labels ?? true);
  const zoom = $derived(stage.zoom.zooms[streamId] ?? null);
  const zoomScale = $derived(zoom?.scale ?? 1);
  const zoomPanX = $derived(zoom?.panX ?? 0);
  const zoomPanY = $derived(zoom?.panY ?? 0);
  const isZoomed = $derived(zoomScale > 1.01);

  const strokeOpacity = (updated: number) =>
    overrideDrawings ? 1 : Math.min(1, Math.max(0, (strokeLifetimeMs - (clock - updated)) / strokeFadeMs));

  const activePings = $derived<StagePing[]>(
    !app.settings.show_stage_annotations
      ? []
      : overridePings !== undefined
        ? overridePings
        : (stage.pings.items[streamId] ?? []),
  );

  const activeLasers = $derived<StageLaser[]>(
    !app.settings.show_stage_annotations
      ? []
      : overrideLasers !== undefined
        ? overrideLasers
        : Object.entries(stage.laser.lasers)
            .filter(([k]) => k.startsWith(`${streamId}:`))
            .map(([, v]) => v),
  );

  const activeDrawings = $derived<StageStroke[]>(
    !app.settings.show_stage_annotations
      ? []
      : overrideDrawings !== undefined
        ? overrideDrawings
        : (stage.draw.strokes[streamId] ?? []),
  );

  const annotating = $derived(activePings.length > 0 || activeLasers.length > 0 || activeDrawings.length > 0);

  const clock = $derived.by(() => {
    if (!annotating) return 0;
    void frameClock.frame;
    return performance.now();
  });

  const laserModeOn = $derived(interactive && stage.laser.mode === streamId);
  const drawModeOn = $derived(interactive && stage.draw.mode === streamId);

  // Pointer gesture state (distinguishes Draw mode, quick click = Ping, hold/drag = Laser or Pan when zoomed, double-click = Fullscreen)
  let downAt = 0;
  let downButton = 0;
  let downPos: [number, number] | null = null;
  let lastPanPos: [number, number] | null = null;
  let downNorm: [number, number] | null = null;
  let holdLaserActive = $state(false);
  let drawStrokeActive = $state(false);
  let panActive = $state(false);
  let holdTimer: ReturnType<typeof setTimeout> | null = null;
  let clickTimer: ReturnType<typeof setTimeout> | null = null;

  /** Returns normalized position `[0..1]` inside the unzoomed fitted video box. */
  function toFittedNorm(clientX: number, clientY: number, clamp = false): [number, number] | null {
    if (!boxEl || fit.w <= 0 || fit.h <= 0) return null;
    const [fx, fy] = fittedRaw(clientX, clientY);
    const vx = zoomPanX + fx / zoomScale;
    const vy = zoomPanY + fy / zoomScale;
    if (!clamp && (vx < 0 || vy < 0 || vx > 1 || vy > 1)) return null;
    return [fx, fy];
  }

  /** Returns normalized video coordinates `[0..1]` accounting for current zoom & pan. */
  function toNormalized(clientX: number, clientY: number, clamp = false): [number, number] | null {
    const f = toFittedNorm(clientX, clientY, clamp);
    if (!f) return null;
    const vx = zoomPanX + f[0] / zoomScale;
    const vy = zoomPanY + f[1] / zoomScale;
    return [Math.min(1, Math.max(0, vx)), Math.min(1, Math.max(0, vy))];
  }

  /** Maps a normalized video coordinate `(vx, vy)` to pixel coordinates inside `fit`. */
  function videoToFitPx(vx: number, vy: number): [number, number] {
    return [(vx - zoomPanX) * zoomScale * fit.w, (vy - zoomPanY) * zoomScale * fit.h];
  }

  /** Builds a smooth midpoint quadratic Bezier SVG path for a persistent stroke in `fit` pixel coordinates. */
  function smoothStrokePath(pts: [number, number][]): string {
    if (pts.length === 0) return '';
    const [x0, y0] = videoToFitPx(pts[0][0], pts[0][1]);
    if (pts.length === 1) return `M ${x0.toFixed(1)} ${y0.toFixed(1)} L ${x0.toFixed(1)} ${y0.toFixed(1)}`;
    if (pts.length === 2) {
      const [x1, y1] = videoToFitPx(pts[1][0], pts[1][1]);
      return `M ${x0.toFixed(1)} ${y0.toFixed(1)} L ${x1.toFixed(1)} ${y1.toFixed(1)}`;
    }
    let d = `M ${x0.toFixed(1)} ${y0.toFixed(1)}`;
    for (let i = 1; i < pts.length - 1; i++) {
      const [cx, cy] = videoToFitPx(pts[i][0], pts[i][1]);
      const [nx, ny] = videoToFitPx(pts[i + 1][0], pts[i + 1][1]);
      const mx = (cx + nx) * 0.5;
      const my = (cy + ny) * 0.5;
      d += ` Q ${cx.toFixed(1)} ${cy.toFixed(1)} ${mx.toFixed(1)} ${my.toFixed(1)}`;
    }
    const [xn, yn] = videoToFitPx(pts[pts.length - 1][0], pts[pts.length - 1][1]);
    d += ` L ${xn.toFixed(1)} ${yn.toFixed(1)}`;
    return d;
  }

  function strokeDiameterPx(widthIdx: number): number {
    const base = [4.0, 7.2, 12.4][widthIdx] ?? 7.2;
    return Math.max(1.8, base * (Math.max(240, fit.h) / 1080) * zoomScale * annotScale);
  }

  function clearHoldTimer() {
    if (holdTimer) {
      clearTimeout(holdTimer);
      holdTimer = null;
    }
  }

  function clearClickTimer() {
    if (clickTimer) {
      clearTimeout(clickTimer);
      clickTimer = null;
    }
  }

  function onWheel(e: WheelEvent) {
    if (!interactive || fit.w <= 0 || fit.h <= 0) return;
    const f = toFittedNorm(e.clientX, e.clientY);
    if (!f) return;
    e.preventDefault();
    e.stopPropagation();
    const dy = e.deltaMode === 1 ? e.deltaY * 32 : e.deltaMode === 2 ? e.deltaY * 300 : e.deltaY;
    stage.zoom.zoomAt(streamId, dy, f[0], f[1]);
  }

  const pointers = new Map<number, [number, number]>();
  let pinch: { dist: number; mx: number; my: number } | null = null;
  let strokeStartedAt = 0;

  function fittedRaw(clientX: number, clientY: number): [number, number] {
    const rect = boxEl!.getBoundingClientRect();
    return [(clientX - rect.left - fit.x) / fit.w, (clientY - rect.top - fit.y) / fit.h];
  }

  function pinchShape() {
    const [a, b] = [...pointers.values()];
    return { dist: Math.max(1, Math.hypot(a[0] - b[0], a[1] - b[1])), mx: (a[0] + b[0]) * 0.5, my: (a[1] + b[1]) * 0.5 };
  }

  function dropGesture() {
    clearHoldTimer();
    clearClickTimer();
    if (drawStrokeActive) {
      drawStrokeActive = false;
      stage.draw.endOwnStroke(streamId);
      if (performance.now() - strokeStartedAt < 320) stage.draw.undoOwn(streamId);
    }
    if (holdLaserActive || laserModeOn) {
      holdLaserActive = false;
      stage.laser.update(streamId, null);
    }
    panActive = false;
    downPos = null;
    lastPanPos = null;
    downNorm = null;
  }

  function onPointerDown(e: PointerEvent) {
    if (!interactive) return;
    const touch = e.pointerType === 'touch';
    if (touch) {
      if (e.isPrimary) pointers.clear();
      pointers.set(e.pointerId, [e.clientX, e.clientY]);
      try {
        (e.currentTarget as HTMLElement)?.setPointerCapture(e.pointerId);
      } catch {}
      if (pointers.size > 2) return;
      if (pointers.size === 2) {
        if (fit.w <= 0 || fit.h <= 0) return;
        dropGesture();
        pinch = pinchShape();
        stage.zoom.gestureOwned = true;
        return;
      }
    }
    // Middle click resets zoom on quick click or pans on drag
    if (e.button === 1) {
      e.preventDefault();
      downAt = performance.now();
      downButton = 1;
      downPos = [e.clientX, e.clientY];
      lastPanPos = [e.clientX, e.clientY];
      panActive = false;
      try {
        (e.currentTarget as HTMLElement)?.setPointerCapture(e.pointerId);
      } catch {}
      return;
    }
    if (e.button !== 0) return;
    const norm = toNormalized(e.clientX, e.clientY);
    if (!norm) return;
    downAt = performance.now();
    downButton = 0;
    downPos = [e.clientX, e.clientY];
    lastPanPos = [e.clientX, e.clientY];
    downNorm = norm;
    holdLaserActive = false;
    panActive = false;
    clearHoldTimer();
    if (touch && (drawModeOn || laserModeOn || isZoomed)) stage.zoom.gestureOwned = true;

    if (drawModeOn) {
      e.stopPropagation();
      drawStrokeActive = true;
      strokeStartedAt = performance.now();
      stage.draw.startOwnStroke(streamId, norm[0], norm[1]);
      try {
        (e.currentTarget as HTMLElement)?.setPointerCapture(e.pointerId);
      } catch {}
      return;
    }

    if (touch && laserModeOn) {
      holdLaserActive = true;
      stage.laser.update(streamId, norm);
    }

    if (!laserModeOn && !isZoomed) {
      holdTimer = setTimeout(() => {
        if (downNorm) {
          holdLaserActive = true;
          if (touch) stage.zoom.gestureOwned = true;
          stage.laser.update(streamId, downNorm);
        }
      }, touch ? 260 : 165);
    }
    try {
      (e.currentTarget as HTMLElement)?.setPointerCapture(e.pointerId);
    } catch {}
  }

  function onPointerMove(e: PointerEvent) {
    if (!interactive) return;
    const touch = e.pointerType === 'touch';
    if (touch && pointers.has(e.pointerId)) pointers.set(e.pointerId, [e.clientX, e.clientY]);
    if (pinch) {
      if (pointers.size >= 2 && fit.w > 0 && fit.h > 0) {
        const next = pinchShape();
        const [fx, fy] = fittedRaw(next.mx, next.my);
        const [pfx, pfy] = fittedRaw(pinch.mx, pinch.my);
        stage.zoom.pinch(streamId, next.dist / pinch.dist, fx, fy, pfx, pfy);
        pinch = next;
      }
      return;
    }
    if (drawStrokeActive) {
      const clampedNorm = toNormalized(e.clientX, e.clientY, true);
      if (clampedNorm) stage.draw.appendOwnStroke(streamId, clampedNorm[0], clampedNorm[1]);
      return;
    }
    const norm = toNormalized(e.clientX, e.clientY);
    if (laserModeOn && !downPos) {
      if (!touch) stage.laser.update(streamId, norm);
      return;
    }
    if (!downPos) return;
    const dist = Math.hypot(e.clientX - downPos[0], e.clientY - downPos[1]);

    // When zoomed in (and laser/draw mode is off) or middle-mouse dragging: drag pans the zoomed video
    if ((downButton === 1 || (isZoomed && !laserModeOn && !drawModeOn)) && fit.w > 0 && fit.h > 0) {
      if (!panActive && dist >= 4) {
        clearHoldTimer();
        panActive = true;
      }
      if (panActive && lastPanPos) {
        const dx = (e.clientX - lastPanPos[0]) / fit.w;
        const dy = (e.clientY - lastPanPos[1]) / fit.h;
        lastPanPos = [e.clientX, e.clientY];
        stage.zoom.pan(streamId, dx, dy);
      }
      return;
    }

    if (!downNorm) return;
    if (norm) downNorm = norm;
    if (touch && !holdLaserActive && !laserModeOn && dist >= 8) clearHoldTimer();
    if (!holdLaserActive && (laserModeOn || (dist >= 5 && !touch))) {
      clearHoldTimer();
      holdLaserActive = true;
    }
    if (holdLaserActive && norm) {
      stage.laser.update(streamId, norm);
    }
  }

  function onPointerUp(e: PointerEvent) {
    if (!interactive) return;
    const touch = e.pointerType === 'touch';
    clearHoldTimer();
    try {
      (e.currentTarget as HTMLElement)?.releasePointerCapture(e.pointerId);
    } catch {}

    if (touch) {
      pointers.delete(e.pointerId);
      if (pinch) {
        pinch = null;
        stage.zoom.settle(streamId);
        const rest = [...pointers.values()][0];
        if (rest) {
          downAt = 0;
          downButton = 0;
          downPos = rest;
          lastPanPos = rest;
          downNorm = null;
          panActive = true;
        } else {
          stage.zoom.gestureOwned = false;
        }
        return;
      }
      if (pointers.size > 0) return;
      stage.zoom.gestureOwned = false;
    }

    if (drawStrokeActive && e.button === 0) {
      const clampedNorm = toNormalized(e.clientX, e.clientY, true);
      if (clampedNorm) stage.draw.appendOwnStroke(streamId, clampedNorm[0], clampedNorm[1]);
      drawStrokeActive = false;
      stage.draw.endOwnStroke(streamId);
      downPos = null;
      lastPanPos = null;
      downNorm = null;
      return;
    }

    const elapsed = performance.now() - downAt;
    const dist = downPos ? Math.hypot(e.clientX - downPos[0], e.clientY - downPos[1]) : 999;

    if (e.button === 1) {
      if (!panActive && elapsed < 260 && dist < 6 && isZoomed) {
        stage.zoom.reset(streamId);
      }
      panActive = false;
      downPos = null;
      lastPanPos = null;
      return;
    }

    if (e.button !== 0) return;
    const norm = toNormalized(e.clientX, e.clientY) ?? downNorm;

    if (panActive) {
      panActive = false;
    } else if (holdLaserActive) {
      holdLaserActive = false;
      if (!laserModeOn || touch) stage.laser.update(streamId, null);
      if (touch && !laserModeOn && norm && dist < 10) stage.pings.trigger(streamId, norm[0], norm[1]);
    } else if (!drawModeOn && !touch && norm && elapsed < 250 && dist < 6) {
      // Delay single-click ping slightly so a double-click (fullscreen toggle) cancels it cleanly
      if (clickTimer) {
        clearClickTimer();
      } else {
        const [nx, ny] = norm;
        clickTimer = setTimeout(() => {
          clickTimer = null;
          stage.pings.trigger(streamId, nx, ny);
        }, 180);
      }
    }
    downPos = null;
    lastPanPos = null;
    downNorm = null;
  }

  function onPointerCancel(e: PointerEvent) {
    if (!interactive) return;
    pointers.delete(e.pointerId);
    if (pinch) {
      pinch = null;
      stage.zoom.settle(streamId);
    }
    if (pointers.size === 0) stage.zoom.gestureOwned = false;
    clearHoldTimer();
    panActive = false;
    downPos = null;
    lastPanPos = null;
    downNorm = null;
    if (drawStrokeActive) {
      drawStrokeActive = false;
      stage.draw.endOwnStroke(streamId);
    }
    if (holdLaserActive || laserModeOn) {
      holdLaserActive = false;
      stage.laser.update(streamId, null);
    }
  }

  function onPointerLeave(e: PointerEvent) {
    if (!interactive || e.pointerType === 'touch') return;
    if (drawStrokeActive) return;
    clearHoldTimer();
    panActive = false;
    downPos = null;
    lastPanPos = null;
    downNorm = null;
    if (holdLaserActive || laserModeOn) {
      holdLaserActive = false;
      stage.laser.update(streamId, null);
    }
  }

  function easeOutCubic(t: number): number {
    return 1 - Math.pow(1 - Math.min(1, Math.max(0, t)), 3);
  }
</script>

<div
  bind:this={boxEl}
  class="annotations-layer"
  class:interactive
  class:laser-cursor={laserModeOn || holdLaserActive || drawModeOn}
  class:zoom-pan={isZoomed && !laserModeOn && !holdLaserActive && !drawModeOn}
  class:zoom-panning={panActive}
  role="presentation"
  onwheel={interactive ? onWheel : undefined}
  onpointerdown={interactive ? onPointerDown : undefined}
  onpointermove={interactive ? onPointerMove : undefined}
  onpointerup={interactive ? onPointerUp : undefined}
  onpointercancel={interactive ? onPointerCancel : undefined}
  onpointerleave={interactive ? onPointerLeave : undefined}
>
  {#if fit.w > 0 && fit.h > 0}
    <div
      class="video-fit"
      class:spill={isZoomed}
      style="left:{fit.x}px;top:{fit.y}px;width:{fit.w}px;height:{fit.h}px"
    >
      <!-- Persistent freehand drawings -->
      {#if activeDrawings.length > 0}
        <svg class="laser-svg" viewBox="0 0 {fit.w} {fit.h}" preserveAspectRatio="none">
          {#each activeDrawings as stroke (stroke.stroke_id)}
            {@const sw = strokeDiameterPx(stroke.width)}
            <g opacity={strokeOpacity(stroke.updated)}>
            {#if stroke.pts.length === 1}
              {@const [cx, cy] = videoToFitPx(stroke.pts[0][0], stroke.pts[0][1])}
              <circle cx={cx} cy={cy} r={sw * 0.5 + 1.4} fill="rgb(10 12 18 / 0.54)" />
              <circle cx={cx} cy={cy} r={sw * 0.5} fill={withAlpha(stroke.color, 0.96)} />
            {:else if stroke.pts.length > 1}
              {@const pathD = smoothStrokePath(stroke.pts)}
              <path
                d={pathD}
                fill="none"
                stroke="rgb(10 12 18 / 0.54)"
                stroke-width={sw + 2.8}
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <path
                d={pathD}
                fill="none"
                stroke={withAlpha(stroke.color, 0.96)}
                stroke-width={sw}
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            {/if}
            </g>
          {/each}
        </svg>

        {#each activeDrawings as stroke (stroke.stroke_id)}
          {#if !stroke.done && stroke.pts.length > 0 && clock - stroke.updated < 1200}
            {@const tipFade = Math.min(1, Math.max(0, 1 - (clock - stroke.updated) / 1200))}
            {@const lastPt = stroke.pts[stroke.pts.length - 1]}
            {@const [dx, dy] = videoToFitPx(lastPt[0], lastPt[1])}
            {@const flipLeft = dx > fit.w * 0.8}
            <div class="laser-anchor" style="left:{dx}px;top:{dy}px;opacity:{tipFade}">
              <div
                class="laser-dot"
                style="width:{11 * annotScale}px;height:{11 * annotScale}px;background:{rgb(stroke.color)};border:2px solid #ffffff;box-shadow:0 0 10px {rgb(stroke.color)}"
              ></div>
              {#if showLabels}
                <div
                  class="laser-pill"
                  style="border-radius:{rad(999)}px;border:1px solid {withAlpha(stroke.color, 0.72)};transform:translate({flipLeft ? 'calc(-100% - 12px)' : '12px'}, 10px)"
                >
                  <Avatar user={stroke.user_id} version={stroke.avatar_version} size={15} />
                  <span style="font-size:{ts(10.5)}px;font-weight:600;color:{rgb(stroke.color)}">
                    {stroke.display_name}
                  </span>
                </div>
              {/if}
            </div>
          {/if}
        {/each}
      {/if}

      <!-- Laser pointer trails (styles: 0=Cometa, 1=Neon, 2=Tracejado, 3=Ponto) -->
      {#if activeLasers.length > 0}
        <svg class="laser-svg" viewBox="0 0 {fit.w} {fit.h}" preserveAspectRatio="none">
          {#each activeLasers as laser (laser.user_id)}
            {@const lStyle = laser.style ?? 0}
            {#if lStyle !== 3 && laser.trail.length > 1}
              {@const fullPts = laser.trail.map((pt) => videoToFitPx(pt.x, pt.y).map((v) => v.toFixed(1)).join(",")).join(" ")}
              {#if lStyle === 2}
                <polyline
                  points={fullPts}
                  fill="none"
                  stroke={withAlpha(laser.color, 0.72)}
                  stroke-width={9 * annotScale}
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-dasharray="{10 * annotScale} {9 * annotScale}"
                />
                <polyline
                  points={fullPts}
                  fill="none"
                  stroke={withAlpha(0xffffff, 0.94)}
                  stroke-width={3.2 * annotScale}
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-dasharray="{10 * annotScale} {9 * annotScale}"
                />
              {:else}
                {#if lStyle === 1}
                  <polyline
                    points={fullPts}
                    fill="none"
                    stroke={withAlpha(laser.color, 0.28)}
                    stroke-width={22 * annotScale}
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  />
                {/if}
                {#each laser.trail.slice(1) as pt, i (pt.at)}
                  {@const prev = laser.trail[i]}
                  {@const age = Math.min(1, Math.max(0, (clock - pt.at) / laserTrailMs))}
                  {@const posFrac = (i + 1) / Math.max(1, laser.trail.length - 1)}
                  {@const alpha = Math.pow(1 - age, 1.4) * (0.2 + 0.8 * posFrac)}
                  {#if alpha > 0.02}
                    {@const [x1, y1] = videoToFitPx(prev.x, prev.y)}
                    {@const [x2, y2] = videoToFitPx(pt.x, pt.y)}
                    <line
                      {x1}
                      {y1}
                      {x2}
                      {y2}
                      stroke={withAlpha(laser.color, (lStyle === 1 ? 0.78 : 0.45) * alpha)}
                      stroke-width={(lStyle === 1 ? 15 : 9.5) * annotScale * (0.35 + 0.65 * posFrac)}
                      stroke-linecap="round"
                    />
                    <line
                      {x1}
                      {y1}
                      {x2}
                      {y2}
                      stroke={withAlpha(0xffffff, (lStyle === 1 ? 0.96 : 0.9) * alpha)}
                      stroke-width={(lStyle === 1 ? 4.8 : 3.2) * annotScale * (0.4 + 0.6 * posFrac)}
                      stroke-linecap="round"
                    />
                  {/if}
                {/each}
              {/if}
            {/if}
          {/each}
        </svg>
      {/if}

      <!-- Active Stage Pings (multiple concurrent pings + 4 customizable styles) -->
      {#each activePings as ping (ping.id)}
        {@const elapsed = Math.max(0, clock - ping.at)}
        {@const t = Math.min(1, elapsed / pingDurationMs)}
        {#if t < 1}
          {@const pStyle = ping.style ?? 0}
          {@const fade = t < 0.72 ? 1 : 1 - easeOutCubic((t - 0.72) / 0.28)}
          {@const r1t = Math.min(1, elapsed / (pingDurationMs * 0.45))}
          {@const r1Scale = (0.2 + 1.85 * easeOutCubic(r1t)) * annotScale}
          {@const r1Alpha = (1 - r1t) * fade}
          {@const r2t = Math.min(1, Math.max(0, (elapsed - pingDurationMs * 0.08) / (pingDurationMs * 0.48)))}
          {@const r2Scale = (0.2 + 2.25 * easeOutCubic(r2t)) * annotScale}
          {@const r2Alpha = elapsed >= pingDurationMs * 0.08 ? (1 - r2t) * fade * 0.85 : 0}
          {@const pop = (elapsed < 160 ? 0.55 + 0.45 * easeOutCubic(elapsed / 160) : 1 + 0.08 * Math.sin(elapsed * 0.01)) * annotScale}
          {@const [px, py] = videoToFitPx(ping.x, ping.y)}
          {@const flipBelow = py < fit.h * 0.16}
          {@const shiftX = px < fit.w * 0.14 ? '15%' : px > fit.w * 0.86 ? '-85%' : '-50%'}
          {@const pillOffsetPx = Math.round(20 * annotScale)}
          <div class="ping-anchor" style="left:{px}px;top:{py}px;opacity:{fade}">
            <!-- Ambient radial glow -->
            <div
              class="ping-glow"
              style="width:{84 * annotScale}px;height:{84 * annotScale}px;background:radial-gradient(circle, {withAlpha(ping.color, pStyle === 2 ? 0.58 : 0.42)} 0%, {withAlpha(ping.color, 0)} 70%)"
            ></div>
            <!-- Expanding sonar ring 1 -->
            {#if r1Alpha > 0.01}
              <div
                class="ping-ring"
                style="border-color:{withAlpha(ping.color, r1Alpha * 0.95)};background:{pStyle === 2 ? withAlpha(ping.color, r1Alpha * 0.18) : 'transparent'};box-shadow:0 0 14px {withAlpha(ping.color, r1Alpha * 0.55)};transform:translate(-50%, -50%) scale({r1Scale})"
              ></div>
            {/if}
            <!-- Expanding sonar ring 2 -->
            {#if r2Alpha > 0.01}
              <div
                class="ping-ring"
                style="border-color:{withAlpha(0xffffff, r2Alpha * 0.8)};box-shadow:0 0 12px {withAlpha(ping.color, r2Alpha * 0.5)};transform:translate(-50%, -50%) scale({r2Scale})"
              ></div>
            {/if}
            <!-- Style 1: Alvo / Crosshair reticle -->
            {#if pStyle === 1}
              <div
                class="ping-crosshair-ring"
                style="border-color:{withAlpha(ping.color, 0.9)};transform:translate(-50%, -50%) scale({pop})"
              ></div>
              <div class="ping-tick ping-tick-h" style="background:{rgb(ping.color)};box-shadow:0 0 8px {rgb(ping.color)};transform:translate(-50%, -50%) scale({pop})"></div>
              <div class="ping-tick ping-tick-v" style="background:{rgb(ping.color)};box-shadow:0 0 8px {rgb(ping.color)};transform:translate(-50%, -50%) scale({pop})"></div>
            {/if}
            <!-- Style 3: Estrela / Spark burst -->
            {#if pStyle === 3}
              <div
                class="ping-star-ray ping-star-h"
                style="background:linear-gradient(90deg, transparent 0%, {rgb(ping.color)} 35%, #ffffff 50%, {rgb(ping.color)} 65%, transparent 100%);transform:translate(-50%, -50%) scale({pop})"
              ></div>
              <div
                class="ping-star-ray ping-star-v"
                style="background:linear-gradient(180deg, transparent 0%, {rgb(ping.color)} 35%, #ffffff 50%, {rgb(ping.color)} 65%, transparent 100%);transform:translate(-50%, -50%) scale({pop})"
              ></div>
            {/if}
            <!-- Target bullseye & glowing center core -->
            <div
              class="ping-core"
              style="background:{rgb(ping.color)};box-shadow:0 0 14px {withAlpha(ping.color, 0.95)}, 0 2px 6px rgb(0 0 0 / 0.65);transform:translate(-50%, -50%) scale({pop})"
            >
              <div class="ping-core-inner"></div>
            </div>
            <!-- User badge pill (Avatar + Display Name) -->
            {#if showLabels}
              <div
                class="ping-pill"
                style="border-radius:{rad(999)}px;border:1px solid {withAlpha(ping.color, 0.78)};box-shadow:0 4px 14px rgb(0 0 0 / 0.55), 0 0 12px {withAlpha(ping.color, 0.28)};transform:translate({shiftX}, {flipBelow ? pillOffsetPx + 'px' : 'calc(-100% - ' + pillOffsetPx + 'px)'})"
              >
                <Avatar user={ping.user_id} version={ping.avatar_version} size={18} />
                <span style="font-size:{ts(FONT_SM - 0.5)}px;font-weight:600;color:{rgb(ping.color)}">
                  {ping.display_name}
                </span>
              </div>
            {/if}
          </div>
        {/if}
      {/each}

      <!-- Active Laser Pointer tips & user badges -->
      {#each activeLasers as laser (laser.user_id)}
        {@const age = clock - laser.updated}
        {@const fade = age < stageLaserTtlMs * 0.65 ? 1 : Math.max(0, 1 - (age - stageLaserTtlMs * 0.65) / (stageLaserTtlMs * 0.35))}
        {#if fade > 0.01}
          {@const lStyle = laser.style ?? 0}
          {@const [lx, ly] = videoToFitPx(laser.x, laser.y)}
          {@const flipLeft = lx > fit.w * 0.8}
          <div class="laser-anchor" style="left:{lx}px;top:{ly}px;opacity:{fade}">
            <div
              class="laser-halo"
              style="width:{(lStyle === 1 ? 44 : 34) * annotScale}px;height:{(lStyle === 1 ? 44 : 34) * annotScale}px;background:radial-gradient(circle, {withAlpha(laser.color, lStyle === 1 ? 0.95 : 0.85)} 0%, {withAlpha(laser.color, 0)} 72%)"
            ></div>
            {#if lStyle === 3}
              <div
                class="laser-precision-ring"
                style="width:{24 * annotScale}px;height:{24 * annotScale}px;border-color:{withAlpha(laser.color, 0.9)}"
              ></div>
            {/if}
            <div
              class="laser-dot"
              style="width:{13 * annotScale}px;height:{13 * annotScale}px;background:#ffffff;border:2.5px solid {rgb(laser.color)};box-shadow:0 0 12px {rgb(laser.color)}, 0 0 4px #ffffff"
            ></div>
            {#if showLabels}
              <div
                class="laser-pill"
                style="border-radius:{rad(999)}px;border:1px solid {withAlpha(laser.color, 0.72)};transform:translate({flipLeft ? 'calc(-100% - 12px)' : '12px'}, 10px)"
              >
                <Avatar user={laser.user_id} version={laser.avatar_version} size={15} />
                <span style="font-size:{ts(10.5)}px;font-weight:600;color:{rgb(laser.color)}">
                  {laser.display_name}
                </span>
              </div>
            {/if}
          </div>
        {/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .annotations-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    user-select: none;
  }
  .annotations-layer.interactive {
    pointer-events: auto;
    cursor: pointer;
    touch-action: none;
  }
  .annotations-layer.zoom-pan {
    cursor: grab;
  }
  .annotations-layer.zoom-panning {
    cursor: grabbing;
  }
  .annotations-layer.laser-cursor {
    cursor: crosshair;
  }
  .video-fit {
    position: absolute;
    pointer-events: none;
    overflow: hidden;
  }
  .video-fit.spill {
    overflow: visible;
  }
  .laser-svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    overflow: visible;
  }
  .ping-anchor,
  .laser-anchor {
    position: absolute;
    width: 0;
    height: 0;
    pointer-events: none;
  }
  .ping-glow {
    position: absolute;
    border-radius: 9999px;
    transform: translate(-50%, -50%);
  }
  .ping-ring {
    position: absolute;
    width: 58px;
    height: 58px;
    border-radius: 9999px;
    border: 2.5px solid;
  }
  .ping-crosshair-ring {
    position: absolute;
    width: 44px;
    height: 44px;
    border-radius: 9999px;
    border: 2px dashed;
  }
  .ping-tick {
    position: absolute;
    border-radius: 9999px;
  }
  .ping-tick-h {
    width: 62px;
    height: 2.5px;
    mask-image: linear-gradient(90deg, #000 0%, #000 32%, transparent 32%, transparent 68%, #000 68%, #000 100%);
  }
  .ping-tick-v {
    width: 2.5px;
    height: 62px;
    mask-image: linear-gradient(180deg, #000 0%, #000 32%, transparent 32%, transparent 68%, #000 68%, #000 100%);
  }
  .ping-star-ray {
    position: absolute;
    border-radius: 9999px;
  }
  .ping-star-h {
    width: 72px;
    height: 4px;
  }
  .ping-star-v {
    width: 4px;
    height: 72px;
  }
  .ping-core {
    position: absolute;
    width: 18px;
    height: 18px;
    border-radius: 9999px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .ping-core-inner {
    width: 7px;
    height: 7px;
    border-radius: 9999px;
    background: #ffffff;
  }
  .ping-pill {
    position: absolute;
    left: 0;
    top: 0;
    height: 26px;
    padding: 0 10px 0 4px;
    display: flex;
    align-items: center;
    gap: 6px;
    background: rgb(12 14 20 / 0.9);
    white-space: nowrap;
  }
  .laser-halo {
    position: absolute;
    border-radius: 9999px;
    transform: translate(-50%, -50%);
  }
  .laser-precision-ring {
    position: absolute;
    border-radius: 9999px;
    border: 1.8px solid;
    transform: translate(-50%, -50%);
  }
  .laser-dot {
    position: absolute;
    border-radius: 9999px;
    transform: translate(-50%, -50%);
  }
  .laser-pill {
    position: absolute;
    left: 0;
    top: 0;
    height: 22px;
    padding: 0 8px 0 4px;
    display: flex;
    align-items: center;
    gap: 5px;
    background: rgb(12 14 20 / 0.88);
    white-space: nowrap;
  }
</style>
