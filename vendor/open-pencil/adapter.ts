// Imhotep adapter for the OpenPencil preview parser. Only expose supported layers.
export const FRAGMENT = "fragment";
export interface TreeNode {
  type: string;
  props: Record<string, unknown>;
  children: (TreeNode | string)[];
}
export const DESIGN_JSX_ELEMENTS = [
  "Frame",
  "Text",
  "Rectangle",
  "Ellipse",
  "Button",
  "Input",
  "Form",
  "Card",
  "Navigation",
  "Avatar",
].map((name) => ({
  name,
  runtimeType: name.toLowerCase(),
  streamedProp: name === "Text" ? "text" : undefined,
}));
export function appendAll<T>(target: T[], items: Iterable<T>) {
  for (const value of items) target.push(value);
}
