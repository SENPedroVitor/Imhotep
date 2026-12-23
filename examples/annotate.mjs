export default function annotate(doc, { text }) {
  return doc.nodes
    .filter((n) => n.type === "frame" && !n.parentId)
    .map((n) => ({
      type: "comment",
      id: crypto.randomUUID(),
      nodeId: n.id,
      text,
    }));
}
