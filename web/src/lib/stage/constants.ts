export const stagePalette = [0xff4b6e, 0x38bdf8, 0x34d399, 0xfbbf24, 0xa78bfa, 0xf472b6, 0xfb923c, 0x2dd4bf, 0xa3e635, 0xffffff];
export const pingStyles = ['Sonar', 'Alvo', 'Pulso', 'Estrela'];
export const laserStyles = ['Cometa', 'Neon', 'Tracejado', 'Ponto'];
export const annotationSizes = ['Compacto', 'Normal', 'Grande'];
export const pingDurations = ['Rápido (1,6s)', 'Normal (2,6s)', 'Longo (4,0s)'];
export const laserTrailLengths = ['Curto', 'Médio', 'Longo'];

/** How long a pinned stream takes to fill the stage, at normal motion, in seconds. */
export const focusSeconds = 0.42;

export const resolutionLabels = ['360p', '480p', '720p', '1080p', '1440p'];
export const rateLabels = ['15 FPS', '30 FPS', '60 FPS'];
export const shareSizes: [number, number][] = [[640, 360], [854, 480], [1280, 720], [1920, 1080], [2560, 1440]];
export const frameRates = [15, 30, 60];

/** `AudioShareMode`. */
export const audioModeNone = 0;
export const audioModeDesktop = 1;
export const audioModeSelected = 2;
export const audioModeAllApps = 3;

/** Bits of where a watched stream is shown (`ON_STAGE` / `IN_PIP`). */
export const onStageBit = 1;
export const inPipBit = 2;

export const streamZoomMin = 1;
export const streamZoomMax = 8;

export const stagePingMs = 2600;
export const stageLaserTtlMs = 520;
export const stageLaserTrailMs = 360;
export const pingCooldownMs = 350;
export const laserSendMs = 16;
export const drawSendMs = 20;
export const maxStageStrokes = 120;
export const maxStrokePts = 1200;
export const strokeLifetimeMs = 20_000;
export const strokeFadeMs = 1500;
export const drawAccessLabels = ['Todos', 'Escolher', 'Ninguém'];
export const controlsIdleMs = 2600;
export const watchingEveryMs = 20_000;
export const pipBoundsKey = 'telinha.pip.bounds';

export const drawWidths = ['Fino', 'Médio', 'Grosso'];
export const drawSwatches = [0xff4b6e, 0xfb923c, 0xfbbf24, 0x34d399, 0x38bdf8, 0xa78bfa, 0xffffff];
export const quickReactions = ['🔥', '😂', '💀', '❤️', '👏', '😮', '🎉'];
export const stageReactionMs = 2400;

export const screenGifCooldownMs = 4000;
