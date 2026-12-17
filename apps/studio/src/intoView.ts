/** A failure message is brought into view: the button that caused it can be far below. */
export function intoView(node: HTMLElement) {
  node.scrollIntoView({ block: "nearest" });
}
