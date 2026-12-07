// The interface metrics `ts`, `rad` and `dn` scale by (text size, corners, density), as
// state: changing them in Configurações re-lays out everything at once, as in GPUI.
export const metrics = $state({ text: 1, radius: 1, density: 1 });
