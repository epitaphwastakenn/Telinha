export const months = ['janeiro', 'fevereiro', 'março', 'abril', 'maio', 'junho', 'julho', 'agosto', 'setembro', 'outubro', 'novembro', 'dezembro'];
export const weekdays = ['domingo', 'segunda-feira', 'terça-feira', 'quarta-feira', 'quinta-feira', 'sexta-feira', 'sábado'];

export interface Stamps {
  day: string;
  date: string;
  full: string;
  stamp: string;
  clock: string;
}

export const pad = (n: number) => String(n).padStart(2, '0');
export const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
export const clockOf = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;
export const dateLine = (d: Date) => `${d.getDate()} de ${months[d.getMonth()]} de ${d.getFullYear()}`;
export const fullLine = (d: Date) => `${weekdays[d.getDay()]}, ${dateLine(d)} às ${clockOf(d)}`;

export function stampOf(d: Date, now = new Date()): string {
  const yesterday = new Date(now.getTime() - 86_400_000);
  if (dayKey(d) === dayKey(now)) return `Hoje às ${clockOf(d)}`;
  if (dayKey(d) === dayKey(yesterday)) return `Ontem às ${clockOf(d)}`;
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()} ${clockOf(d)}`;
}

export function stampsOf(at: Date, now = new Date()): Stamps {
  return { day: dayKey(at), date: dateLine(at), full: fullLine(at), stamp: stampOf(at, now), clock: clockOf(at) };
}
