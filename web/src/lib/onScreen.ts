const waiting = new WeakMap<Element, () => void>();
let observer: IntersectionObserver | null = null;

export function onScreen(el: Element, seen: () => void) {
  observer ??= new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      waiting.get(entry.target)?.();
      waiting.delete(entry.target);
      observer?.unobserve(entry.target);
    }
  });
  waiting.set(el, seen);
  observer.observe(el);
  return {
    destroy() {
      waiting.delete(el);
      observer?.unobserve(el);
    },
  };
}
