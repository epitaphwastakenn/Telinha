/// One emoji (flags, keycaps and ZWJ sequences included), not arbitrary text.
export function isEmoji(value: unknown): value is string {
  return typeof value === "string" && value.length > 0 && value.length <= 32
    && !/[\s<>]/.test(value)
    && /\p{Extended_Pictographic}|\p{Regional_Indicator}|⃣/u.test(value)
    && !/\p{L}/u.test(value);
}
