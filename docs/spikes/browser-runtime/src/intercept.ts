export type Target = { url: URL; multipart: boolean };

export function postTarget(form: HTMLFormElement, by: HTMLElement | null): Target | undefined {
  const attribute = (name: string) =>
    by?.getAttribute(`form${name}`) ?? form.getAttribute(name) ?? "";
  const url = new URL(attribute("action"), location.href);
  const ours = url.origin === location.origin && !attribute("target");
  return ours && attribute("method").toLowerCase() === "post"
    ? { url, multipart: attribute("enctype") === "multipart/form-data" }
    : undefined;
}
