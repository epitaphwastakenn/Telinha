const colorKeys = ["base", "panel", "elevated", "accent", "text", "muted", "border"];
const gradientKeys = ["angle", "start", "end", "strength", "dark", "light"];
export function isColor(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 0xFFFFFF;
}
function object(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
function colors(value: unknown): boolean {
  return object(value) && Object.keys(value).length === 7 && colorKeys.every(key => isColor(value[key]));
}
function fraction(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 1;
}
function pair(value: unknown): boolean {
  return Array.isArray(value) && value.length === 2 && value.every(isColor);
}
/** The gradient behind a theme's glass (ThemeGradient in the app). */
export function isGradient(value: unknown): boolean {
  return object(value) && Object.keys(value).length === gradientKeys.length
    && gradientKeys.every(key => key in value)
    && typeof value.angle === "number" && Number.isFinite(value.angle) && value.angle >= 0 && value.angle <= 360
    && fraction(value.start) && fraction(value.end) && value.start < value.end && fraction(value.strength)
    && pair(value.dark) && pair(value.light);
}
export function isTheme(value: unknown): boolean {
  if (!object(value)) return false;
  // Themes without a gradient leave the key out, as before gradients existed.
  const keys = Object.keys(value).length;
  const gradient = "gradient" in value;
  return keys === (gradient ? 4 : 3) && (!gradient || isGradient(value.gradient))
    && typeof value.name === "string"
    && [...value.name.trim()].length >= 1 && [...value.name.trim()].length <= 32
    && colors(value.dark) && colors(value.light);
}
export function isAppearance(value: unknown): boolean {
  return object(value) && Object.keys(value).length === 3 && ["Dark", "Light", "Oled"].includes(value.mode as string)
    && isTheme(value.design) && Array.isArray(value.custom_themes) && value.custom_themes.length <= 24
    && value.custom_themes.every(isTheme);
}
