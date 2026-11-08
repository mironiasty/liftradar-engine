// Page helpers for the developer pages (dev/figures-cartoon.html, dev/figures-fantasy.html, dev/sheet.html), not the app.

import './dev.css';

export function setStatus(message: string | null) {
  const el = document.getElementById('status');
  if (!el) return;
  if (message === null) el.remove();
  else el.textContent = message;
}

export function requireWebGPU() {
  if (navigator.gpu) return true;
  setStatus('This view needs WebGPU. Open it in a recent Chrome, Edge or Safari.');
  return false;
}

/** Wire a `.seg` button group: marks the pressed button and reports its value. */
export function segmented(control: string, onChange: (value: string) => void) {
  const group = document.querySelector<HTMLElement>(`.seg[data-control="${control}"]`)!;
  group.addEventListener('click', (e) => {
    const button = (e.target as HTMLElement).closest('button');
    if (!button) return;
    group.querySelectorAll('button').forEach((b) => {
      b.setAttribute('aria-pressed', String(b === button));
    });
    onChange(button.dataset.value!);
  });
}
