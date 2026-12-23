const KEY = "vivuko-form";

type Field = { name: string; value: string; checked: boolean };

function fields(form: HTMLFormElement): HTMLInputElement[] {
  return [...form.elements].filter(
    (element): element is HTMLInputElement =>
      "value" in element &&
      "name" in element &&
      element.name !== "" &&
      !/password|file|hidden/.test((element as HTMLInputElement).type),
  );
}

export function save(form: HTMLFormElement): void {
  const values = fields(form).map(({ name, value, checked }): Field => ({ name, value, checked }));
  sessionStorage.setItem(KEY, JSON.stringify({ id: form.getAttribute("id"), values }));
}

export function restore(): void {
  const saved = sessionStorage.getItem(KEY);
  if (!saved) {
    return;
  }
  sessionStorage.removeItem(KEY);
  const { id, values } = JSON.parse(saved) as { id: string; values: Field[] };
  const form = document.getElementById(id);
  if (!(form instanceof HTMLFormElement)) {
    return;
  }
  for (const [index, field] of fields(form).entries()) {
    const value = values[index];
    if (value?.name === field.name) {
      if (/checkbox|radio/.test(field.type)) {
        field.checked = value.checked;
      } else {
        field.value = value.value;
      }
    }
  }
}
