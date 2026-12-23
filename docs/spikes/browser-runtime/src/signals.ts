import { send } from "./request.ts";

type Signal = { value: unknown; listeners: Set<() => void> };
type CallOptions = { result?: string; optimistic?: unknown; pending?: string; error?: string };

const EVENTS = ["click", "input", "change", "keydown", "focusin", "focusout", "pointerover"];
const signals = new Map<string, Signal>();

function signal(id: string): Signal {
  const known = signals.get(id) ?? { value: undefined, listeners: new Set() };
  signals.set(id, known);
  return known;
}

function set(id: string, value: unknown): void {
  const current = signal(id);
  if (Object.is(current.value, value)) {
    return;
  }
  current.value = value;
  for (const element of document.querySelectorAll(`[data-s~="${CSS.escape(id)}"]`)) {
    element.textContent = String(value);
  }
  for (const listener of current.listeners) {
    listener();
  }
}

async function call(fn: string, args: unknown, options: CallOptions): Promise<void> {
  const { result, pending, error } = options;
  const before = result && signal(result).value;
  if (result && "optimistic" in options) {
    set(result, options.optimistic);
  }
  if (pending) {
    set(pending, true);
  }
  try {
    const response = await send(
      `/_fn/${fn}`,
      { method: "POST", body: JSON.stringify(args) },
      {
        "Content-Type": "application/json",
        "X-Vivuko-Rpc": "1",
        "Idempotency-Key": crypto.randomUUID(),
      },
    );
    const value = await response.json();
    if (!response.ok) {
      throw value.message;
    }
    if (result) {
      set(result, value);
    }
  } catch (reason) {
    if (result) {
      set(result, before);
    }
    if (error) {
      set(error, String(reason));
    }
  } finally {
    if (pending) {
      set(pending, false);
    }
  }
}

for (const type of EVENTS) {
  addEventListener(
    type,
    (event) => {
      const source = (event.target as Element).closest?.(`[data-on-${type}]`);
      if (source) {
        const action = source.getAttribute(`data-on-${type}`);
        void import(`/_assets/${action}.js`).then((module) =>
          module.default({ signal, set, call }, event, source),
        );
      }
    },
    true,
  );
}

for (const state of document.querySelectorAll('script[type="vivuko/state"]')) {
  for (const [id, value] of Object.entries(JSON.parse(state.textContent || "{}"))) {
    set(id, value);
  }
}
