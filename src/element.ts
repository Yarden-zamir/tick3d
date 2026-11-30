// Finds a page element by selector. It stops the start-up when the page has no such element of that type.
export function element<T extends Element>(selector: string, type: new () => T): T {
  const found = document.querySelector(selector);
  if (!(found instanceof type)) throw new Error(`missing element ${selector}`);
  return found;
}

// Plays a CSS animation class again, even when the element already has it. Reading the layout between the
// remove and the add makes the browser see two separate changes.
export function replayClass(target: HTMLElement, name: string): void {
  target.classList.remove(name);
  target.getBoundingClientRect();
  target.classList.add(name);
}
